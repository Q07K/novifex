//! A program in a pseudo console of Windows (ConPTY), in one job with everything that it starts.

use super::Size;
use std::ffi::c_void;
use std::fs::File;
use std::io::{Error, Result};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
    SetConsoleCtrlHandler,
};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicAccountingInformation, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::Pipes::{CreatePipe, PeekNamedPipe};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_JOB_LIST,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

impl Size {
    fn coord(self) -> COORD {
        // Nothing sensible is outside of this, and Windows takes no negative numbers.
        let inside = |n: u16| n.clamp(1, 2000) as i16;
        COORD {
            X: inside(self.columns),
            Y: inside(self.rows),
        }
    }
}

pub struct Pty {
    /// `None` after it was closed.
    console: Mutex<Option<HPCON>>,
    process: OwnedHandle,
    /// Windows ends every process in it when this handle closes, also when the app crashes.
    job: OwnedHandle,
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(ok: i32) -> Result<()> {
    if ok == 0 {
        return Err(Error::last_os_error());
    }
    Ok(())
}

/// The end to read from and the end to write to.
fn pipe() -> Result<(OwnedHandle, OwnedHandle)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: both places are ours, and the handles are only owned if the call worked.
    unsafe {
        check(CreatePipe(&mut read, &mut write, null(), 0))?;
        Ok((
            OwnedHandle::from_raw_handle(read),
            OwnedHandle::from_raw_handle(write),
        ))
    }
}

fn job() -> Result<OwnedHandle> {
    // SAFETY: a new unnamed job with default security; the handle is checked before it is owned.
    let job = unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(raw)
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: the pointer and the size describe `limits`.
    check(unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    })?;
    Ok(job)
}

/// How many bytes wait in a pipe. 0 also if it is closed.
pub fn ready(output: &File) -> usize {
    let mut count = 0;
    // SAFETY: only the number is asked for.
    let ok = unsafe {
        PeekNamedPipe(
            output.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut count,
            null_mut(),
        )
    };
    if ok == 0 { 0 } else { count as usize }
}

impl Pty {
    /// Starts `line` and gives the pipes to type into and to read from. Somebody has to read until the end, or the
    /// program stops at some time. `variables` is a block as Windows wants it: "NAME=value" with a zero after each and
    /// after all.
    pub fn start(
        line: &str,
        folder: &str,
        variables: &[u16],
        size: Size,
    ) -> Result<(Self, File, File)> {
        let (typed, input) = pipe()?;
        let (output, printed) = pipe()?;
        let job = job()?;
        let mut console: HPCON = 0;
        // SAFETY: Windows keeps copies of both handles, so ours may close at the end of this function.
        let result = unsafe {
            // A program that was started without Ctrl+C, as from some shells, passes that on to its children.
            SetConsoleCtrlHandler(None, 0);
            CreatePseudoConsole(
                size.coord(),
                typed.as_raw_handle(),
                printed.as_raw_handle(),
                0,
                &mut console,
            )
        };
        if result < 0 {
            return Err(Error::from_raw_os_error(result));
        }
        match start_in(line, folder, variables, console, &job) {
            Ok(process) => {
                let console = Mutex::new(Some(console));
                let pty = Self {
                    console,
                    process,
                    job,
                };
                Ok((pty, File::from(input), File::from(output)))
            }
            Err(error) => {
                // Nobody reads what it still prints, so this end has to be gone first.
                drop(output);
                // SAFETY: it was just made, and nothing else knows it.
                unsafe { ClosePseudoConsole(console) };
                Err(error)
            }
        }
    }

    pub fn resize(&self, size: Size) {
        let console = self.console.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(console) = *console {
            // SAFETY: it is open for as long as the lock is held.
            unsafe { ResizePseudoConsole(console, size.coord()) };
        }
    }

    /// Lets the console print the rest and end, together with the programs in it. The pipe ends then. Older versions of
    /// Windows wait in here until everything is read, so the thread that reads must not call this.
    pub fn close_console(&self) {
        let console = self
            .console
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(console) = console {
            // SAFETY: it was taken out, so nobody else can use or close it.
            unsafe { ClosePseudoConsole(console) };
        }
    }

    /// Waits for the end of the first program and gives its code, or `None` if it goes on after this time.
    pub fn wait(&self, time: Duration) -> Option<u32> {
        let process = self.process.as_raw_handle();
        let mut code = 0;
        // SAFETY: the handle is open. The code of a program that runs would look like a real one, so the wait comes first.
        unsafe {
            if WaitForSingleObject(process, time.as_millis() as u32) != WAIT_OBJECT_0 {
                return None;
            }
            GetExitCodeProcess(process, &mut code);
        }
        Some(code)
    }

    /// How many programs run in it, with the first one.
    pub fn count(&self) -> u32 {
        let mut about = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: the pointer and the size describe `about`.
        unsafe {
            QueryInformationJobObject(
                self.job.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut about).cast(),
                size_of_val(&about) as u32,
                null_mut(),
            )
        };
        about.ActiveProcesses
    }

    /// The numbers of the programs in it, 64 at most.
    fn ids(&self) -> Vec<u32> {
        let mut room = [0usize; 65];
        // SAFETY: the room is larger than the head of the list, and the size says how large. If there are more, Windows calls
        // that an error and fills it all the same.
        unsafe {
            QueryInformationJobObject(
                self.job.as_raw_handle(),
                JobObjectBasicProcessIdList,
                room.as_mut_ptr().cast(),
                size_of_val(&room) as u32,
                null_mut(),
            );
            let list = &*room.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>();
            let ids = std::slice::from_raw_parts(
                list.ProcessIdList.as_ptr(),
                list.NumberOfProcessIdsInList as usize,
            );
            ids.iter().map(|id| *id as u32).collect()
        }
    }

    /// The files of the programs in it, for example "node.exe".
    pub fn names(&self) -> Vec<String> {
        self.ids().into_iter().filter_map(name_of).collect()
    }

    /// Ends all programs in it at once.
    pub fn end(&self) {
        // SAFETY: the handle is open.
        unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) };
    }
}

/// The file name of a running program.
fn name_of(id: u32) -> Option<String> {
    let mut room = [0u16; 1024];
    let mut len = room.len() as u32;
    // SAFETY: the handle is checked before it is owned, and `len` says how much room there is.
    unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if program.is_null() {
            return None;
        }
        let program = OwnedHandle::from_raw_handle(program);
        let room = room.as_mut_ptr();
        check(QueryFullProcessImageNameW(
            program.as_raw_handle(),
            0,
            room,
            &mut len,
        ))
        .ok()?;
    }
    let path = String::from_utf16_lossy(&room[..len as usize]);
    Some(path.rsplit('\\').next()?.into())
}

/// Starts the program in this console. It is in the job from its first moment, so nothing that it starts can get away.
fn start_in(
    line: &str,
    folder: &str,
    variables: &[u16],
    console: HPCON,
    job: &OwnedHandle,
) -> Result<OwnedHandle> {
    let mut size = 0;
    // SAFETY: the first call only asks for the size. All that the list points to lives until it is deleted: the job, and
    // the console, which stands in the list itself. The texts end with a zero, and Windows may write into `line`.
    unsafe {
        InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut size);
        let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list: LPPROC_THREAD_ATTRIBUTE_LIST = room.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(list, 2, 0, &mut size))?;
        let jobs: [HANDLE; 1] = [job.as_raw_handle()];
        let set = |name: u32, value: *const c_void, size: usize| {
            check(UpdateProcThreadAttribute(
                list,
                0,
                name as usize,
                value,
                size,
                null_mut(),
                null(),
            ))
        };
        let mut made = PROCESS_INFORMATION::default();
        let started = set(
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
            console as *const c_void,
            size_of::<HPCON>(),
        )
        .and_then(|()| {
            set(
                PROC_THREAD_ATTRIBUTE_JOB_LIST,
                jobs.as_ptr().cast(),
                size_of_val(&jobs),
            )
        })
        .and_then(|()| {
            let mut info = STARTUPINFOEXW::default();
            info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            // Without this, the program would get the input and output of the app if there are any.
            info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            info.lpAttributeList = list;
            let mut line = wide(line);
            check(CreateProcessW(
                null(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                variables.as_ptr().cast(),
                wide(folder).as_ptr(),
                &info.StartupInfo,
                &mut made,
            ))
        });
        DeleteProcThreadAttributeList(list);
        started?;
        CloseHandle(made.hThread);
        Ok(OwnedHandle::from_raw_handle(made.hProcess))
    }
}

/// `GetVersion` tells programs an older one, so this asks deeper.
pub fn build() -> u32 {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    // SAFETY: zeros are fine for every field, and the size says how much may be written.
    unsafe {
        let mut version: OSVERSIONINFOW = std::mem::zeroed();
        version.dwOSVersionInfoSize = size_of_val(&version) as u32;
        RtlGetVersion(&mut version);
        version.dwBuildNumber
    }
}

/// Waits until this is true. A busy computer may need many seconds for a program that takes none otherwise.
#[cfg(test)]
pub fn until(is: impl Fn() -> bool) -> bool {
    let since = std::time::Instant::now();
    while !is() {
        if since.elapsed() > Duration::from_secs(60) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::Arc;
    use windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE;

    /// Handles of all programs in the job, to see later whether they have ended.
    fn all_in(pty: &Pty) -> Vec<OwnedHandle> {
        let open = |id| {
            // SAFETY: the handle is checked before it is owned.
            unsafe {
                let program = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
                assert!(!program.is_null());
                OwnedHandle::from_raw_handle(program)
            }
        };
        pty.ids().into_iter().map(open).collect()
    }

    fn is_over(process: &OwnedHandle) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(process.as_raw_handle(), 0) == WAIT_OBJECT_0 }
    }

    #[test]
    fn everything_that_a_shell_starts_is_counted_and_ends_with_it() {
        let variables: Vec<u16> = std::env::vars()
            .flat_map(|(name, value)| wide(&format!("{name}={value}")))
            .chain([0])
            .collect();
        let size = Size {
            columns: 80,
            rows: 24,
        };
        let (pty, mut input, mut output) =
            Pty::start("cmd.exe /D", "C:\\", &variables, size).unwrap();
        let text = Arc::new(Mutex::new(String::new()));
        let reader = std::thread::spawn({
            let text = Arc::clone(&text);
            move || {
                let mut room = [0; 4096];
                while let Ok(len @ 1..) = output.read(&mut room) {
                    let new = String::from_utf8_lossy(&room[..len]);
                    text.lock().unwrap().push_str(&new);
                }
            }
        });
        assert!(until(|| pty.count() == 1));

        // A child of a child of the shell, which goes on for ever.
        let long = b"cmd /D /c cmd /D /c ping -t 127.0.0.1\r";
        input.write_all(long).unwrap();
        // Ctrl+C only reaches a program that has begun.
        assert!(until(|| text.lock().unwrap().contains("TTL=")));
        assert_eq!(pty.count(), 4);
        let mut names = pty.names();
        names.sort_by_key(|name| name.to_lowercase());
        let names = names.join(" ").to_lowercase();
        assert_eq!(names, "cmd.exe cmd.exe cmd.exe ping.exe");
        input.write_all(b"\x03").unwrap();
        assert!(until(|| pty.count() == 1), "{}", pty.count());
        assert_eq!(pty.wait(Duration::ZERO), None);

        input.write_all(long).unwrap();
        assert!(until(|| pty.count() == 4), "{}", pty.count());
        let all = all_in(&pty);
        assert_eq!(all.len(), 4);
        assert!(!all.iter().any(is_over));
        pty.end();
        assert!(until(|| all.iter().all(is_over)));
        assert_eq!(pty.count(), 0);
        assert!(pty.wait(Duration::ZERO).is_some());
        pty.close_console();
        reader.join().unwrap();
    }

    #[test]
    fn nothing_goes_on_when_the_job_is_let_go() {
        let size = Size {
            columns: 80,
            rows: 24,
        };
        let line = "cmd.exe /D /c cmd /D /c ping -t 127.0.0.1";
        let root = std::env::var("SystemRoot").unwrap();
        let variables: Vec<u16> = [
            format!("PATH={root}\\System32"),
            format!("SystemRoot={root}"),
        ]
        .iter()
        .flat_map(|line| wide(line))
        .chain([0])
        .collect();
        let (pty, _input, mut output) = Pty::start(line, "C:\\", &variables, size).unwrap();
        let reader = std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
        assert!(until(|| pty.count() == 3), "{}", pty.count());
        let all = all_in(&pty);
        // As when the app crashes: nobody ends anything, only the handles close.
        let console = pty.console.lock().unwrap().take().unwrap();
        drop(pty);
        assert!(until(|| all.iter().all(is_over)));
        // SAFETY: it was taken out above.
        unsafe { ClosePseudoConsole(console) };
        reader.join().unwrap().unwrap();
    }

    #[test]
    fn a_program_that_does_not_exist_is_an_error() {
        let size = Size {
            columns: 80,
            rows: 24,
        };
        assert!(Pty::start("no-such-program.exe", "C:\\", &[0, 0], size).is_err());
        assert!(Pty::start("cmd.exe", "C:\\no\\such\\folder", &[0, 0], size).is_err());
    }
}
