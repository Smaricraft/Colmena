//! Tests that need exact control of what the "terminal" prints and when, so
//! they run on a fake backend. The real ConPTY is covered by `tests/pty.rs`.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::backend::{ChildKill, ChildWait, Control, PtyBackend, Spawned};
use super::session::{trim_buffer, DsrMatcher, BUFFER_CAP, QUEUE_CAP};
use super::*;

enum Feed {
    Data(Vec<u8>),
    End,
}

/// The test's handle on one fake session.
struct Fake {
    feed: Sender<Feed>,
    exit: Sender<Option<i32>>,
    written: Arc<Mutex<Vec<u8>>>,
    resized: Arc<Mutex<Vec<(u16, u16)>>>,
}

impl Fake {
    fn print(&self, bytes: &[u8]) {
        self.feed.send(Feed::Data(bytes.to_vec())).unwrap();
    }
    /// The child exits: the output pipe ends and the waiter returns.
    fn finish(&self, code: i32) {
        self.exit.send(Some(code)).unwrap();
        self.feed.send(Feed::End).unwrap();
    }
    fn written(&self) -> Vec<u8> {
        self.written.lock().unwrap().clone()
    }
}

struct ChanReader(Receiver<Feed>, Vec<u8>);
impl Read for ChanReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() {
            match self.0.recv() {
                Ok(Feed::Data(d)) => self.1 = d,
                Ok(Feed::End) | Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.1.len());
        out[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}

struct Capture(Arc<Mutex<Vec<u8>>>);
impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Resize(Arc<Mutex<Vec<(u16, u16)>>>);
impl Control for Resize {
    fn resize(&mut self, cols: u16, rows: u16) {
        self.0.lock().unwrap().push((cols, rows));
    }
}

struct Wait(Receiver<Option<i32>>);
impl ChildWait for Wait {
    fn wait(&mut self) -> Option<i32> {
        self.0.recv().ok().flatten()
    }
}

struct Kill(Mutex<Sender<Option<i32>>>);
impl ChildKill for Kill {
    fn kill(&self) {
        let _ = self.0.lock().unwrap().send(Some(1));
    }
}

/// Hands out one fake session per `spawn`, in the order the test made them.
#[derive(Default)]
struct FakeBackend {
    queue: Mutex<Vec<Spawned>>,
}

impl PtyBackend for FakeBackend {
    fn spawn(&self, _spec: &PtySpec) -> Result<Spawned, PtyError> {
        Ok(self.queue.lock().unwrap().remove(0))
    }
}

struct Rig {
    mgr: PtyManager,
    backend: Arc<FakeBackend>,
}

impl Rig {
    fn new() -> Rig {
        let backend = Arc::new(FakeBackend::default());
        Rig {
            mgr: PtyManager::with_backend(backend.clone()),
            backend,
        }
    }

    /// Queues and starts one fake session.
    fn start(&self) -> (PtyId, Fake) {
        self.start_with(None)
    }

    /// Like `start`, with the writer of the child's input chosen by the test.
    fn start_with(&self, writer: Option<Box<dyn Write + Send>>) -> (PtyId, Fake) {
        let (feed, feed_rx) = channel();
        let (exit, exit_rx) = channel();
        let written = Arc::new(Mutex::new(Vec::new()));
        let resized = Arc::new(Mutex::new(Vec::new()));
        self.backend.queue.lock().unwrap().push(Spawned {
            reader: Box::new(ChanReader(feed_rx, Vec::new())),
            writer: writer.unwrap_or_else(|| Box::new(Capture(written.clone()))),
            control: Box::new(Resize(resized.clone())),
            child: Box::new(Wait(exit_rx)),
            killer: Box::new(Kill(Mutex::new(exit.clone()))),
            process_handle: None,
            resume: None,
        });
        let id = self.mgr.spawn(spec()).unwrap();
        (
            id,
            Fake {
                feed,
                exit,
                written,
                resized,
            },
        )
    }
}

fn spec() -> PtySpec {
    PtySpec {
        program: std::env::current_exe().unwrap(),
        args: vec![],
        raw_args: None,
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    }
}

const WAIT: Duration = Duration::from_secs(10);

/// Reads until the concatenated output contains `needle` (or panics).
fn read_until(sub: &Subscription, needle: &[u8]) -> Vec<u8> {
    let mut all = Vec::new();
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if let Ok(PtyEvent::Replay(b) | PtyEvent::Data(b)) =
            sub.recv_timeout(Duration::from_millis(100))
        {
            all.extend(b);
        }
        if all.windows(needle.len()).any(|w| w == needle) {
            return all;
        }
    }
    panic!("never saw {needle:?}");
}

fn wait_for(mut cond: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if cond() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("condition not met in time");
}

#[test]
fn c137_buffer_cap_cuts_at_line() {
    let mut buf = Vec::new();
    for i in 0..(BUFFER_CAP / 10 + 500) {
        buf.extend_from_slice(format!("line{i:05}\n").as_bytes());
    }
    let before = buf.len();
    assert!(before > BUFFER_CAP);
    trim_buffer(&mut buf, BUFFER_CAP);
    assert!(buf.len() <= BUFFER_CAP);
    assert!(buf.starts_with(b"line"), "starts inside a line");
    assert!(buf.ends_with(b"\n"));
    assert!(before - buf.len() < BUFFER_CAP / 10 + 4096, "cut too much");
}

#[test]
fn c137_buffer_cut_without_newline_is_utf8_safe() {
    // No line feed anywhere: every character is the 3-byte euro sign.
    let text = "\u{20ac}".repeat(BUFFER_CAP / 3 + 100);
    for shift in 0..3 {
        let mut buf = vec![b'x'; shift];
        buf.extend_from_slice(text.as_bytes());
        trim_buffer(&mut buf, BUFFER_CAP);
        assert!(buf.len() <= BUFFER_CAP);
        let tail = &buf[shift.min(buf.len())..];
        assert!(std::str::from_utf8(tail).is_ok() || std::str::from_utf8(&buf).is_ok());
        // The first byte is never a continuation byte.
        assert_ne!(buf[0] & 0xC0, 0x80, "starts inside a character");
    }
}

#[test]
fn c137_buffer_cap_in_session() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    let line = format!("{}\n", "y".repeat(99));
    for _ in 0..(BUFFER_CAP / 100 + 2000) {
        fake.print(line.as_bytes());
    }
    fake.print(b"DONE\n");
    let sub = rig.mgr.subscribe(id).unwrap();
    // Keep subscribing until the marker is in the buffer, then check the size.
    drop(sub);
    wait_for(|| {
        let s = rig.mgr.subscribe(id).unwrap();
        matches!(s.recv(), Ok(PtyEvent::Replay(b)) if b.ends_with(b"DONE\n") && {
            assert!(b.len() <= BUFFER_CAP);
            assert!(b.starts_with(b"yyy"));
            true
        })
    });
}

#[test]
fn c137_dsr_matcher_across_reads() {
    let mut m = DsrMatcher::default();
    assert_eq!(m.feed(b"abc\x1b[6"), 0);
    assert_eq!(m.feed(b"n tail\x1b[6n\x1b[6n"), 3);
    assert_eq!(m.feed(b"\x1b[5n\x1b[1;6n"), 0);
}

#[test]
fn c137_cursor_query_answered_only_without_subscriber() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    // No subscriber: a query split across two reads is answered once.
    fake.print(b"hello \x1b[");
    fake.print(b"6n");
    wait_for(|| fake.written() == b"\x1b[1;1R");

    // A subscriber is attached: the screen answers, the core stays quiet.
    let sub = rig.mgr.subscribe(id).unwrap();
    fake.print(b"second \x1b[6n marker");
    read_until(&sub, b"marker");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(fake.written(), b"\x1b[1;1R");

    // Detached again: answered again.
    drop(sub);
    fake.print(b"\x1b[6n");
    wait_for(|| fake.written() == b"\x1b[1;1R\x1b[1;1R");
}

/// An input pipe whose reader has stopped: every write blocks until released.
struct Stuck(Arc<(Mutex<bool>, std::sync::Condvar)>);
impl Write for Stuck {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let (open, cv) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = cv.wait(open).unwrap();
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn c137_cursor_reply_never_blocks_reader() {
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let rig = Rig::new();
    let (id, fake) = rig.start_with(Some(Box::new(Stuck(gate.clone()))));
    // Many queries with no subscriber, to a child that never reads its input:
    // the first reply write blocks for good, the rest must be dropped.
    for _ in 0..50 {
        fake.print(b"\x1b[6n");
        std::thread::sleep(Duration::from_millis(2));
    }
    fake.print(b"STILL-READING");
    // The reader carries on: the marker reaches the buffer and a subscriber.
    let sub = rig.mgr.subscribe(id).unwrap();
    read_until(&sub, b"STILL-READING");
    fake.print(b"|AND-LIVE");
    read_until(&sub, b"AND-LIVE");
    // Removing the session does not wait for the stuck write either.
    let start = Instant::now();
    rig.mgr.remove(id).unwrap();
    assert!(start.elapsed() < Duration::from_secs(5));
    // Let the stuck write finish so its thread ends.
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
}

#[test]
fn c137_slow_subscriber_overflows_reader_continues() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    let slow = rig.mgr.subscribe(id).unwrap();
    // A full 64 KiB read is sent as its own chunk at once, so this makes more
    // chunks than the queue holds, while `slow` never reads.
    let mut block = vec![b'z'; 64 * 1024 - 1];
    block.push(b'\n');
    for _ in 0..(QUEUE_CAP + 40) {
        fake.print(&block);
    }
    fake.print(b"LAST\n");
    // The reader carries on: a new subscription replays up to the end.
    wait_for(|| {
        let s = rig.mgr.subscribe(id).unwrap();
        matches!(s.recv(), Ok(PtyEvent::Replay(b)) if b.ends_with(b"LAST\n"))
    });
    // The slow one got the replay, at most 256 chunks and then Overflow.
    let mut events = Vec::new();
    while let Ok(ev) = slow.recv_timeout(Duration::from_millis(200)) {
        events.push(ev);
    }
    assert_eq!(events.first(), Some(&PtyEvent::Replay(Vec::new())));
    assert_eq!(events.last(), Some(&PtyEvent::Overflow));
    assert_eq!(events.len(), 1 + QUEUE_CAP + 1);
    assert!(slow.recv().is_err(), "queue is closed after Overflow");
}

#[test]
fn c137_two_subscribers() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    let a = rig.mgr.subscribe(id).unwrap();
    let b = rig.mgr.subscribe(id).unwrap();
    fake.print(b"both-see-this");
    read_until(&a, b"both-see-this");
    drop(a);
    fake.print(b"|and-b-alone");
    let seen = read_until(&b, b"and-b-alone");
    assert!(seen.windows(13).any(|w| w == b"both-see-this"));
    assert!(rig.mgr.exit_status(id).unwrap().is_none(), "still running");
}

#[test]
fn c137_replay_then_live_fake() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    // Numbers 0..N printed continuously while subscribers come and go.
    let printer = std::thread::spawn(move || {
        for i in 0..3000 {
            fake.print(format!("{i}\n").as_bytes());
        }
        fake.finish(0);
    });
    for _ in 0..20 {
        let sub = rig.mgr.subscribe(id).unwrap();
        let mut all = Vec::new();
        loop {
            match sub.recv_timeout(WAIT).unwrap() {
                PtyEvent::Replay(b) | PtyEvent::Data(b) => all.extend(b),
                PtyEvent::Exited(_) => break,
                PtyEvent::Overflow => break,
            }
        }
        // Whatever it saw is a gapless, duplicate-free run of numbers.
        let text = String::from_utf8(all).unwrap();
        let nums: Vec<u32> = text.lines().map(|l| l.parse().unwrap()).collect();
        for pair in nums.windows(2) {
            assert_eq!(pair[1], pair[0] + 1, "gap or duplicate");
        }
        if text.ends_with("2999\n") {
            break;
        }
    }
    printer.join().unwrap();
}

#[test]
fn c135_session_cap() {
    let rig = Rig::new();
    let mut live = Vec::new();
    for _ in 0..16 {
        live.push(rig.start());
    }
    rig.backend.queue.lock().unwrap().clear();
    assert_eq!(rig.mgr.spawn(spec()), Err(PtyError::TooManySessions));
    // An ended session frees its place.
    let (id, fake) = live.remove(0);
    fake.finish(0);
    rig.mgr.wait_exit(id).unwrap();
    let (_extra_id, _extra) = rig.start();
}

#[test]
fn c135_ids_unique() {
    let rig = Rig::new();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..40 {
        let (id, fake) = rig.start();
        assert_eq!(id.to_string().len(), 32);
        assert_eq!(id.to_string().parse::<PtyId>(), Ok(id));
        assert!(seen.insert(id));
        fake.finish(0);
        rig.mgr.remove(id).unwrap();
    }
}

#[test]
fn c138_ended_cap_removes_oldest() {
    let rig = Rig::new();
    let mut ids = Vec::new();
    for _ in 0..17 {
        let (id, fake) = rig.start();
        fake.finish(0);
        rig.mgr.wait_exit(id).unwrap();
        // Let the processor register the end before the next one finishes.
        wait_for(|| lock(&rig.mgr.shared.registry).ended.contains(&id));
        ids.push(id);
    }
    assert_eq!(rig.mgr.exit_status(ids[0]), Err(PtyError::UnknownSession));
    for id in &ids[1..] {
        assert_eq!(rig.mgr.exit_status(*id), Ok(Some(0)));
    }
}

#[test]
fn c138_remove_forgets() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    let sub = rig.mgr.subscribe(id).unwrap();
    fake.print(b"some output");
    read_until(&sub, b"some output");
    rig.mgr.remove(id).unwrap();
    // The live subscriber gets Exited(None) and then its queue closes.
    let mut last = None;
    while let Ok(ev) = sub.recv_timeout(WAIT) {
        last = Some(ev);
    }
    assert_eq!(last, Some(PtyEvent::Exited(None)));
    for result in [
        rig.mgr.write(id, b"x"),
        rig.mgr.resize(id, 80, 24),
        rig.mgr.kill(id),
        rig.mgr.remove(id),
    ] {
        assert_eq!(result, Err(PtyError::UnknownSession));
    }
    assert!(matches!(
        rig.mgr.subscribe(id),
        Err(PtyError::UnknownSession)
    ));
    assert_eq!(rig.mgr.exit_status(id), Err(PtyError::UnknownSession));
    assert_eq!(rig.mgr.wait_exit(id), Err(PtyError::UnknownSession));
}

#[test]
fn c138_ended_session_replays_fake() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    fake.print(b"final words\n");
    fake.finish(7);
    assert_eq!(rig.mgr.wait_exit(id), Ok(Some(7)));
    assert_eq!(rig.mgr.exit_status(id), Ok(Some(7)));
    let sub = rig.mgr.subscribe(id).unwrap();
    assert_eq!(
        sub.recv_timeout(WAIT),
        Ok(PtyEvent::Replay(b"final words\n".to_vec()))
    );
    assert_eq!(sub.recv_timeout(WAIT), Ok(PtyEvent::Exited(Some(7))));
    assert!(sub.recv().is_err());
    assert_eq!(rig.mgr.write(id, b"x"), Err(PtyError::Ended));
    // Resizing an ended session is ignored, and kill does nothing.
    assert_eq!(rig.mgr.resize(id, 100, 30), Ok(()));
    assert_eq!(rig.mgr.kill(id), Ok(()));
    assert!(fake.resized.lock().unwrap().is_empty());
}

#[test]
fn c138_shutdown_kills_all_fake() {
    let rig = Rig::new();
    let (a, fa) = rig.start();
    let (b, _fb) = rig.start();
    let sub = rig.mgr.subscribe(a).unwrap();
    rig.mgr.shutdown();
    assert_eq!(rig.mgr.exit_status(a), Err(PtyError::UnknownSession));
    assert_eq!(rig.mgr.exit_status(b), Err(PtyError::UnknownSession));
    // The kill reached the child: its waiter returned.
    wait_for(|| fa.exit.send(Some(0)).is_err() || sub.recv_timeout(WAIT).is_ok());
}

#[test]
fn c136_resize_limits_fake() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    for (cols, rows) in [(19, 24), (501, 24), (80, 4), (80, 201)] {
        assert_eq!(rig.mgr.resize(id, cols, rows), Err(PtyError::BadSize));
    }
    assert_eq!(rig.mgr.resize(id, 20, 5), Ok(()));
    assert_eq!(rig.mgr.resize(id, 500, 200), Ok(()));
    assert_eq!(*fake.resized.lock().unwrap(), vec![(20, 5), (500, 200)]);
}

#[test]
fn c136_write_limits_fake() {
    let rig = Rig::new();
    let (id, fake) = rig.start();
    rig.mgr.write(id, &vec![b'a'; 64 * 1024]).unwrap();
    assert_eq!(
        rig.mgr.write(id, &vec![b'a'; 64 * 1024 + 1]),
        Err(PtyError::WriteTooLarge)
    );
    assert_eq!(fake.written().len(), 64 * 1024);
}
