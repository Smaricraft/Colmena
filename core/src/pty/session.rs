//! One terminal session: its buffer, its subscribers and the threads that feed
//! them (C-137, C-138).
//!
//! Three threads per session:
//! - the **io reader** only reads the PTY and forwards what it reads;
//! - the **processor** owns the buffer, the batching, the cursor query answer
//!   and the subscribers. It never blocks on a subscriber;
//! - the **waiter** waits for the child, then closes the pseudoconsole.
//!
//! Terminal bytes are never logged anywhere in this file (C-139).

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvError, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::backend::{ChildKill, ChildWait, Control};
use super::{PtyId, Shared};

/// How much output a session keeps for replay.
pub(crate) const BUFFER_CAP: usize = 1024 * 1024;
/// When the buffer trims and finds no line feed this close to the cut, it cuts
/// at the next UTF-8 character boundary instead.
const LINE_SEARCH: usize = 4096;
/// A chunk for subscribers is sent after this long...
const BATCH_DELAY: Duration = Duration::from_millis(16);
/// ...or at this size, whichever comes first.
const BATCH_MAX: usize = 64 * 1024;
/// Chunks a subscriber may have waiting before it is dropped.
pub(crate) const QUEUE_CAP: usize = 256;
/// After the child exits, how long we wait for the output pipe to end.
const DRAIN_GRACE: Duration = Duration::from_secs(3);

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a [`Subscription`] yields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    /// The buffered output at the time of subscribing. Always first.
    Replay(Vec<u8>),
    /// New output.
    Data(Vec<u8>),
    /// The session ended. `None` when the exit code is unknown. Always last.
    Exited(Option<i32>),
    /// The subscriber fell behind and was dropped. Always last. Subscribe again
    /// for a fresh replay.
    Overflow,
}

struct QueueState {
    items: VecDeque<PtyEvent>,
    /// How many of `items` are `Data` chunks: only those count against the bound.
    data: usize,
    closed: bool,
}

/// A subscriber's bounded queue (C-137).
pub(crate) struct SubQueue {
    state: Mutex<QueueState>,
    cv: Condvar,
    gone: AtomicBool,
}

impl SubQueue {
    pub(crate) fn new() -> Arc<SubQueue> {
        Arc::new(SubQueue {
            state: Mutex::new(QueueState {
                items: VecDeque::new(),
                data: 0,
                closed: false,
            }),
            cv: Condvar::new(),
            gone: AtomicBool::new(false),
        })
    }

    /// Queues a chunk. Returns `false` when the subscriber is gone or was just
    /// dropped for being too slow.
    fn push_data(&self, bytes: Vec<u8>) -> bool {
        if self.gone.load(Ordering::Acquire) {
            return false;
        }
        let mut st = lock(&self.state);
        if st.closed {
            return false;
        }
        if st.data >= QUEUE_CAP {
            st.items.push_back(PtyEvent::Overflow);
            st.closed = true;
            self.cv.notify_all();
            return false;
        }
        st.items.push_back(PtyEvent::Data(bytes));
        st.data += 1;
        self.cv.notify_all();
        true
    }

    /// Queues the replay, which is not counted against the bound.
    pub(crate) fn push_replay(&self, bytes: Vec<u8>) {
        lock(&self.state).items.push_back(PtyEvent::Replay(bytes));
        self.cv.notify_all();
    }

    /// Queues the last item and closes the queue.
    pub(crate) fn finish(&self, ev: PtyEvent) {
        let mut st = lock(&self.state);
        if !st.closed {
            st.items.push_back(ev);
            st.closed = true;
        }
        self.cv.notify_all();
    }

    fn is_gone(&self) -> bool {
        self.gone.load(Ordering::Acquire)
    }
}

/// The receiving end of a session's output (C-137).
///
/// Whoever holds it drains it on their own thread. Dropping it does not stop
/// the session.
pub struct Subscription {
    pub(crate) queue: Arc<SubQueue>,
}

impl Subscription {
    /// Blocks for the next item. `Err` once the queue is closed and empty.
    pub fn recv(&self) -> Result<PtyEvent, RecvError> {
        let mut st = lock(&self.queue.state);
        loop {
            if let Some(ev) = st.items.pop_front() {
                if matches!(ev, PtyEvent::Data(_)) {
                    st.data -= 1;
                }
                return Ok(ev);
            }
            if st.closed {
                return Err(RecvError);
            }
            st = self.queue.cv.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Like [`recv`](Self::recv), with a time limit.
    pub fn recv_timeout(&self, timeout: Duration) -> Result<PtyEvent, RecvTimeoutError> {
        let deadline = Instant::now() + timeout;
        let mut st = lock(&self.queue.state);
        loop {
            if let Some(ev) = st.items.pop_front() {
                if matches!(ev, PtyEvent::Data(_)) {
                    st.data -= 1;
                }
                return Ok(ev);
            }
            if st.closed {
                return Err(RecvTimeoutError::Disconnected);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            st = self
                .queue
                .cv
                .wait_timeout(st, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.queue.gone.store(true, Ordering::Release);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Running,
    Ended(Option<i32>),
}

pub(crate) struct Inner {
    /// The last [`BUFFER_CAP`] bytes of output. Includes `pending`.
    buffer: Vec<u8>,
    /// Output read but not yet sent to subscribers.
    pending: Vec<u8>,
    pending_since: Option<Instant>,
    subs: Vec<Arc<SubQueue>>,
    pub(crate) status: Status,
    removed: bool,
}

pub(crate) struct Session {
    pub(crate) id: PtyId,
    pub(crate) inner: Mutex<Inner>,
    pub(crate) ended_cv: Condvar,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    /// Set when the session is over. A write that is stuck holds the writer's
    /// lock, so closing never waits for it: the holder drops the writer when
    /// its write returns.
    writer_closed: AtomicBool,
    control: Mutex<Option<Box<dyn Control>>>,
    killer: Box<dyn ChildKill>,
    job: Mutex<Option<super::JobHandle>>,
}

impl Session {
    pub(crate) fn new(
        id: PtyId,
        writer: Box<dyn Write + Send>,
        control: Box<dyn Control>,
        killer: Box<dyn ChildKill>,
        job: Option<super::JobHandle>,
    ) -> Arc<Session> {
        Arc::new(Session {
            id,
            inner: Mutex::new(Inner {
                buffer: Vec::new(),
                pending: Vec::new(),
                pending_since: None,
                subs: Vec::new(),
                status: Status::Running,
                removed: false,
            }),
            ended_cv: Condvar::new(),
            writer: Mutex::new(Some(writer)),
            writer_closed: AtomicBool::new(false),
            control: Mutex::new(Some(control)),
            killer,
            job: Mutex::new(job),
        })
    }

    pub(crate) fn status(&self) -> Status {
        lock(&self.inner).status
    }

    pub(crate) fn is_running(&self) -> bool {
        self.status() == Status::Running
    }

    /// Writes to the child's input.
    pub(crate) fn write(&self, bytes: &[u8]) -> Result<(), super::PtyError> {
        let mut w = lock(&self.writer);
        let result = match w.as_mut() {
            Some(w) => w
                .write_all(bytes)
                .and_then(|()| w.flush())
                .map_err(|_| super::PtyError::Ended),
            None => Err(super::PtyError::Ended),
        };
        drop(w);
        self.drop_writer_if_closed();
        result
    }

    /// Writes the cursor position replies. Blocks if the child does not read
    /// its input, so only the reply thread calls it. Returns `false` when the
    /// session can take no more input.
    fn write_replies(&self, count: usize) -> bool {
        let mut w = lock(&self.writer);
        let ok = match w.as_mut() {
            Some(w) => (0..count.min(MAX_REPLIES))
                .all(|_| w.write_all(DSR_REPLY).and_then(|()| w.flush()).is_ok()),
            None => false,
        };
        drop(w);
        self.drop_writer_if_closed();
        ok
    }

    /// Called after a holder of the writer's lock lets go. `close_writer` may
    /// have set the flag and missed the lock in between, so look again: if
    /// somebody else holds it now, that holder does the same when it lets go.
    fn drop_writer_if_closed(&self) {
        if self.writer_closed.load(Ordering::Acquire) {
            if let Ok(mut w) = self.writer.try_lock() {
                *w = None;
            }
        }
    }

    /// Drops the writer without ever waiting for a write that is stuck.
    pub(crate) fn close_writer(&self) {
        self.writer_closed.store(true, Ordering::Release);
        self.drop_writer_if_closed();
    }

    pub(crate) fn resize(&self, cols: u16, rows: u16) {
        if let Some(c) = lock(&self.control).as_mut() {
            c.resize(cols, rows);
        }
    }

    /// Ends the whole process tree: closing the job kills every process in it,
    /// and the direct kill covers systems with no job (C-138).
    pub(crate) fn kill(&self) {
        drop(lock(&self.job).take());
        self.killer.kill();
    }

    /// Snapshot and registration under one lock, so no byte is lost or sent
    /// twice between them (C-137).
    pub(crate) fn subscribe(&self) -> Subscription {
        let queue = SubQueue::new();
        let mut g = lock(&self.inner);
        // Send what is still pending to the existing subscribers first: it is
        // in the snapshot below, so the new one must not get it again.
        flush_pending(&mut g);
        queue.push_replay(g.buffer.clone());
        match g.status {
            Status::Ended(code) => queue.finish(PtyEvent::Exited(code)),
            Status::Running => g.subs.push(queue.clone()),
        }
        Subscription { queue }
    }

    /// Blocks until the session ends and gives its exit code.
    pub(crate) fn wait_exit(&self) -> Option<i32> {
        let mut g = lock(&self.inner);
        loop {
            if let Status::Ended(code) = g.status {
                return code;
            }
            g = self.ended_cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Called by `remove`: nothing more will be buffered, subscribers get
    /// `Exited(None)` if they have not had an `Exited`, and the buffer is freed.
    pub(crate) fn mark_removed(&self) {
        let mut g = lock(&self.inner);
        g.removed = true;
        if g.status == Status::Running {
            g.status = Status::Ended(None);
        }
        for sub in g.subs.drain(..) {
            sub.finish(PtyEvent::Exited(None));
        }
        g.buffer = Vec::new();
        g.pending = Vec::new();
        g.pending_since = None;
        drop(g);
        self.close_writer();
        self.ended_cv.notify_all();
    }
}

fn flush_pending(g: &mut Inner) {
    if g.pending.is_empty() {
        return;
    }
    let pending = std::mem::take(&mut g.pending);
    g.pending_since = None;
    for chunk in pending.chunks(BATCH_MAX) {
        g.subs.retain(|s| s.push_data(chunk.to_vec()));
    }
}

/// Trims `buf` to at most `cap` bytes without starting inside a line, or, when
/// there is no line feed near the cut, inside a UTF-8 character (C-137).
pub(crate) fn trim_buffer(buf: &mut Vec<u8>, cap: usize) {
    if buf.len() <= cap {
        return;
    }
    let cut = buf.len() - cap;
    let window_end = (cut + LINE_SEARCH).min(buf.len());
    let start = match buf[cut..window_end].iter().position(|&b| b == b'\n') {
        Some(i) => cut + i + 1,
        None => {
            let mut s = cut;
            // A UTF-8 continuation byte is 0b10xxxxxx; a character has at most 3.
            while s < buf.len() && s < cut + 3 && buf[s] & 0xC0 == 0x80 {
                s += 1;
            }
            s
        }
    };
    buf.drain(..start);
}

/// Finds `ESC [ 6 n` across reads (C-137).
#[derive(Default)]
pub(crate) struct DsrMatcher {
    state: u8,
}

impl DsrMatcher {
    /// Returns how many queries `bytes` completes.
    pub(crate) fn feed(&mut self, bytes: &[u8]) -> usize {
        let mut found = 0;
        for &b in bytes {
            self.state = match (self.state, b) {
                (_, 0x1b) => 1,
                (1, b'[') => 2,
                (2, b'6') => 3,
                (3, b'n') => {
                    found += 1;
                    0
                }
                _ => 0,
            };
        }
        found
    }
}

pub(crate) enum Msg {
    Data(Vec<u8>),
    Eof,
    Exit(Option<i32>),
}

/// How many reply batches may wait for the reply thread; more are dropped.
const REPLY_QUEUE: usize = 4;
/// Most replies written for one batch of queries.
const MAX_REPLIES: usize = 8;

/// The cursor position reply sent while nobody watches the session.
const DSR_REPLY: &[u8] = b"\x1b[1;1R";

pub(crate) fn start_threads(
    session: &Arc<Session>,
    shared: &Arc<Shared>,
    mut reader: Box<dyn Read + Send>,
    mut child: Box<dyn ChildWait>,
) -> std::io::Result<()> {
    let (tx, rx) = mpsc::sync_channel::<Msg>(256);

    let tx_io = tx.clone();
    std::thread::Builder::new()
        .name("colmena-pty-read".into())
        .spawn(move || {
            let mut buf = vec![0u8; BATCH_MAX];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx_io.send(Msg::Data(buf[..n].to_vec())).is_err() {
                            return;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            let _ = tx_io.send(Msg::Eof);
        })?;

    let s = session.clone();
    std::thread::Builder::new()
        .name("colmena-pty-wait".into())
        .spawn(move || {
            let code = child.wait();
            // Close the pseudoconsole while the io reader keeps draining, then
            // the job, so nothing the child left behind survives it.
            drop(lock(&s.control).take());
            drop(lock(&s.job).take());
            let _ = tx.send(Msg::Exit(code));
        })?;

    let s = session.clone();
    let shared = shared.clone();
    std::thread::Builder::new()
        .name("colmena-pty-proc".into())
        .spawn(move || run_processor(rx, &s, &shared))?;
    Ok(())
}

fn run_processor(rx: mpsc::Receiver<Msg>, session: &Arc<Session>, shared: &Arc<Shared>) {
    let mut dsr = DsrMatcher::default();
    let mut exit: Option<Option<i32>> = None;
    let mut grace_end: Option<Instant> = None;
    let mut eof = false;
    let mut replies: Option<mpsc::SyncSender<usize>> = None;

    loop {
        if exit.is_some() && (eof || grace_end.is_some_and(|t| Instant::now() >= t)) {
            break;
        }
        let batch_deadline = lock(&session.inner)
            .pending_since
            .map(|since| since + BATCH_DELAY);
        let deadline = match (batch_deadline, grace_end) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let got = match deadline {
            Some(d) => rx.recv_timeout(d.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match got {
            Ok(Msg::Data(bytes)) => {
                let queries = dsr.feed(&bytes);
                let answer = {
                    let mut g = lock(&session.inner);
                    if g.removed {
                        continue;
                    }
                    g.buffer.extend_from_slice(&bytes);
                    trim_buffer(&mut g.buffer, BUFFER_CAP);
                    g.pending.extend_from_slice(&bytes);
                    g.pending_since.get_or_insert_with(Instant::now);
                    g.subs.retain(|s| !s.is_gone());
                    if g.pending.len() >= BATCH_MAX {
                        flush_pending(&mut g);
                    }
                    queries > 0 && g.subs.is_empty()
                };
                if answer {
                    answer_queries(&mut replies, session, queries);
                }
            }
            Ok(Msg::Eof) => eof = true,
            Ok(Msg::Exit(code)) => {
                exit = Some(code);
                grace_end = Some(Instant::now() + DRAIN_GRACE);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                eof = true;
                exit.get_or_insert(None);
            }
        }
        let mut g = lock(&session.inner);
        let due = g
            .pending_since
            .is_some_and(|since| since.elapsed() >= BATCH_DELAY);
        if due {
            flush_pending(&mut g);
        }
    }

    finish_session(session, shared, exit.flatten());
}

/// Answers `ESC [ 6 n` for a session nobody watches (C-137).
///
/// The reader never writes itself: a child that stops reading its input would
/// block the write for good. A small thread does the writing, fed by a bounded
/// channel, and a reply that does not fit is dropped.
fn answer_queries(
    replies: &mut Option<mpsc::SyncSender<usize>>,
    session: &Arc<Session>,
    count: usize,
) {
    if replies.is_none() {
        let (tx, rx) = mpsc::sync_channel::<usize>(REPLY_QUEUE);
        let s = session.clone();
        let started = std::thread::Builder::new()
            .name("colmena-pty-dsr".into())
            .spawn(move || {
                for count in rx {
                    if !s.write_replies(count) {
                        break;
                    }
                }
            });
        if started.is_err() {
            return;
        }
        *replies = Some(tx);
    }
    if let Some(tx) = replies {
        let _ = tx.try_send(count);
    }
}

fn finish_session(session: &Arc<Session>, shared: &Arc<Shared>, code: Option<i32>) {
    let removed = {
        let mut g = lock(&session.inner);
        flush_pending(&mut g);
        if !g.removed {
            g.status = Status::Ended(code);
            for sub in g.subs.drain(..) {
                sub.finish(PtyEvent::Exited(code));
            }
        }
        session.ended_cv.notify_all();
        g.removed
    };
    session.close_writer();
    drop(lock(&session.control).take());
    drop(lock(&session.job).take());
    if !removed {
        shared.session_ended(session.id);
    }
    log::debug!("pty session {} ended", session.id);
}
