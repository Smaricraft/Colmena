//! Windows-only parts: the Job Object of each session, and the ConPTY spawn
//! used when a spec carries `raw_args` (decision 0005).

use std::ffi::{c_void, OsStr};
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::sync::Arc;
use std::{mem, ptr};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Console::{
    ClosePseudoConsole, CreatePseudoConsole, ResizePseudoConsole, COORD, HPCON,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
    InitializeProcThreadAttributeList, ResumeThread, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    EXTENDED_STARTUPINFO_PRESENT, INFINITE, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

use super::backend::{ChildKill, ChildWait, Control, Spawned};
use super::{PtyError, PtySpec};

fn spawn_err(context: &str, code: impl std::fmt::Display) -> PtyError {
    PtyError::Spawn(format!("{context}: {code}"))
}

/// An owned Win32 handle, closed on drop.
pub(crate) struct OwnedHandle(HANDLE);

// SAFETY: a Win32 kernel handle can be used and closed from any thread.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: we own the handle and close it once.
        unsafe { CloseHandle(self.0) };
    }
}

/// A Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: when the last handle
/// to it closes (on `kill`, on exit, or when the app dies), Windows ends every
/// process still in the job.
pub(crate) struct Job(#[allow(dead_code)] OwnedHandle);

impl Job {
    /// Creates a job and puts the process in it.
    ///
    /// The `raw_args` path starts the child suspended and resumes it after
    /// this call, so no window exists there. On the `portable-pty` path the
    /// child runs for a moment before this call, and a grandchild started at
    /// once could escape the job. Feature 014 accepts that (C-135):
    /// `portable-pty` cannot start a process suspended.
    pub(crate) fn attach(process: usize) -> Result<Job, PtyError> {
        // SAFETY: plain Win32 calls with valid arguments; the info struct is
        // zero-initialised, as the API documents, and fully sized.
        unsafe {
            let job = CreateJobObjectW(ptr::null(), ptr::null());
            if job.is_null() {
                return Err(spawn_err("job object", GetLastError()));
            }
            let job = OwnedHandle(job);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                mem::size_of_val(&info) as u32,
            ) == 0
            {
                return Err(spawn_err("job limits", GetLastError()));
            }
            if AssignProcessToJobObject(job.0, process as HANDLE) == 0 {
                return Err(spawn_err("job assign", GetLastError()));
            }
            Ok(Job(job))
        }
    }
}

// ---- ConPTY spawn for `raw_args` ------------------------------------------
// ConPTY needs Windows 10 1809 or later, which is the app's minimum anyway.

struct ConPty {
    hpc: HPCON,
}

// SAFETY: a pseudoconsole handle may be used from any thread.
unsafe impl Send for ConPty {}

impl Control for ConPty {
    fn resize(&mut self, cols: u16, rows: u16) {
        // SAFETY: `hpc` is live until `drop`.
        unsafe {
            ResizePseudoConsole(
                self.hpc,
                COORD {
                    X: cols as i16,
                    Y: rows as i16,
                },
            )
        };
    }
}

impl Drop for ConPty {
    fn drop(&mut self) {
        // SAFETY: closes the pseudoconsole once. The reader thread keeps
        // draining the output pipe meanwhile (C-138).
        unsafe { ClosePseudoConsole(self.hpc) };
    }
}

struct Process(OwnedHandle);

impl ChildWait for Arc<Process> {
    fn wait(&mut self) -> Option<i32> {
        // SAFETY: the handle is live while the `Arc` is.
        unsafe {
            if WaitForSingleObject(self.0 .0, INFINITE) != WAIT_OBJECT_0 {
                return None;
            }
            let mut code = 0u32;
            if GetExitCodeProcess(self.0 .0, &mut code) == 0 {
                return None;
            }
            Some(code as i32)
        }
    }
}

impl ChildKill for Arc<Process> {
    fn kill(&self) {
        // SAFETY: the handle is live while the `Arc` is.
        unsafe { TerminateProcess(self.0 .0, 1) };
    }
}

fn pipe() -> Result<(OwnedHandle, OwnedHandle), PtyError> {
    let (mut read, mut write): (HANDLE, HANDLE) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: null attributes make both handles non-inheritable.
    let ok = unsafe { CreatePipe(&mut read, &mut write, ptr::null::<SECURITY_ATTRIBUTES>(), 0) };
    if ok == 0 {
        return Err(spawn_err("pipe", unsafe { GetLastError() }));
    }
    Ok((OwnedHandle(read), OwnedHandle(write)))
}

/// The environment block, from the one builder both spawn paths share.
fn environment_block(spec: &PtySpec) -> Vec<u16> {
    let mut block = Vec::new();
    for (key, value) in super::backend::merged_env(spec) {
        block.extend(key.encode_wide());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().collect()
}

/// Quotes the program path for the first part of the command line.
fn quoted_program(program: &OsStr) -> Vec<u16> {
    // A path cannot contain a quote on Windows, so wrapping it is enough.
    let mut out = vec![b'"' as u16];
    out.extend(program.encode_wide());
    out.push(b'"' as u16);
    out
}

/// Starts `spec.program` on a new ConPTY with `spec.raw_args` appended to the
/// command line as is (C-135). The process starts suspended: the manager puts
/// it in its Job Object and then calls `resume`, so no grandchild can start
/// before the job holds it.
pub(super) fn spawn_raw(spec: &PtySpec) -> Result<Spawned, PtyError> {
    let (in_read, in_write) = pipe()?;
    let (out_read, out_write) = pipe()?;

    let mut hpc: HPCON = 0;
    // SAFETY: the handles are live; ConPTY duplicates what it needs.
    let hr = unsafe {
        CreatePseudoConsole(
            COORD {
                X: spec.cols as i16,
                Y: spec.rows as i16,
            },
            in_read.0,
            out_write.0,
            0,
            &mut hpc,
        )
    };
    if hr != 0 {
        return Err(spawn_err("CreatePseudoConsole", format!("HRESULT {hr:#x}")));
    }
    let console = ConPty { hpc };
    drop(in_read);
    drop(out_write);

    let (process, thread) = match start_process(spec, hpc) {
        Ok(started) => started,
        Err(e) => {
            // Close our ends of the pipes before the console: closing a
            // pseudoconsole nobody reads from can hang (C-138).
            drop(out_read);
            drop(in_write);
            drop(console);
            return Err(e);
        }
    };

    let handle = process.0 .0 as usize;
    // SAFETY: both handles are ours and now owned by the `File`s.
    let (reader, writer) = unsafe {
        let r = File::from_raw_handle(out_read.0 as _);
        let w = File::from_raw_handle(in_write.0 as _);
        mem::forget(out_read);
        mem::forget(in_write);
        (r, w)
    };
    Ok(Spawned {
        reader: Box::new(reader),
        writer: Box::new(writer),
        control: Box::new(console),
        child: Box::new(process.clone()),
        killer: Box::new(process),
        process_handle: Some(handle),
        resume: Some(Box::new(move || {
            let thread = thread;
            // SAFETY: the thread handle is live until this closure drops it.
            unsafe { ResumeThread(thread.0) };
        })),
    })
}

/// `CreateProcessW` on the pseudoconsole, suspended. Returns the process and
/// its main thread.
fn start_process(spec: &PtySpec, hpc: HPCON) -> Result<(Arc<Process>, OwnedHandle), PtyError> {
    let raw = spec.raw_args.as_deref().unwrap_or_default();
    // SAFETY: the usual two-step attribute list setup. The buffer (`u64`, so
    // it is aligned for the list) outlives the `CreateProcessW` call and the
    // list is deleted after it.
    unsafe {
        let mut size = 0usize;
        InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size);
        let mut storage = vec![0u64; size.div_ceil(8)];
        let list = storage.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        if InitializeProcThreadAttributeList(list, 1, 0, &mut size) == 0 {
            return Err(spawn_err("attribute list", GetLastError()));
        }
        if UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
            hpc as *const c_void,
            mem::size_of::<HPCON>(),
            ptr::null_mut(),
            ptr::null(),
        ) == 0
        {
            let code = GetLastError();
            DeleteProcThreadAttributeList(list);
            return Err(spawn_err("pseudoconsole attribute", code));
        }

        let mut si: STARTUPINFOEXW = mem::zeroed();
        si.StartupInfo.cb = mem::size_of::<STARTUPINFOEXW>() as u32;
        // As `portable-pty` does: never inherit our own standard handles.
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
        si.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
        si.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
        si.lpAttributeList = list;

        let mut app = wide(spec.program.as_os_str());
        app.push(0);
        let mut cmdline = quoted_program(spec.program.as_os_str());
        cmdline.push(b' ' as u16);
        cmdline.extend(raw.encode_wide());
        cmdline.push(0);
        let mut cwd = wide(spec.cwd.as_os_str());
        cwd.push(0);
        let env = environment_block(spec);

        let mut pi: PROCESS_INFORMATION = mem::zeroed();
        let ok = CreateProcessW(
            app.as_ptr(),
            cmdline.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            env.as_ptr() as *const c_void,
            cwd.as_ptr(),
            &si.StartupInfo,
            &mut pi,
        );
        let err = GetLastError();
        DeleteProcThreadAttributeList(list);
        if ok == 0 {
            return Err(spawn_err("CreateProcessW", err));
        }
        Ok((
            Arc::new(Process(OwnedHandle(pi.hProcess))),
            OwnedHandle(pi.hThread),
        ))
    }
}
