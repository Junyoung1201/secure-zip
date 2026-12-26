use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsStr,
    io::{self, PipeReader, PipeWriter},
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
    sync::mpsc::Receiver,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Isolation::*, *},
    Storage::FileSystem::MoveFileW,
    System::{JobObjects::*, Threading::*},
};

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    unsafe { check(MoveFileW(wide(from).as_ptr(), wide(to).as_ptr())) }
}

// The child checks its own token before accepting any archive bytes.
pub fn isolate() -> io::Result<()> {
    unsafe {
        let mut token = null_mut();
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut token,
        ))?;
        let token = OwnedHandle::from_raw_handle(token);
        let mut yes = 0u32;
        let mut returned = 0;
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut yes).cast(),
            4,
            &mut returned,
        ))?;
        if yes != 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

struct Profile {
    name: Vec<u16>,
    sid: PSID,
}
impl Drop for Profile {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.sid);
            DeleteAppContainerProfile(self.name.as_ptr());
        }
    }
}
struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.0);
        }
    }
}
pub struct Child {
    process: OwnedHandle,
    job: OwnedHandle,
    profile: Vec<u16>,
}
impl Drop for Child {
    fn drop(&mut self) {
        unsafe {
            TerminateJobObject(self.job.as_raw_handle(), 1);
            WaitForSingleObject(self.process.as_raw_handle(), 5000);
            DeleteAppContainerProfile(self.profile.as_ptr());
        }
    }
}

pub fn spawn(input: PipeReader, output: PipeWriter) -> Result<Child> {
    let exe = std::env::current_exe()?;
    let name = wide(format!(
        "SecureZip.Worker.{}.{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut sid = null_mut();
    unsafe {
        let hr = CreateAppContainerProfile(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            null(),
            0,
            &mut sid,
        );
        ensure!(hr >= 0, "AppContainer 생성 오류 ({hr:#x})");
        let mut profile = Profile { name, sid };
        let caps = SECURITY_CAPABILITIES {
            AppContainerSid: sid,
            ..Default::default()
        };
        let handles = [input.as_raw_handle(), output.as_raw_handle()];
        for h in handles {
            check(SetHandleInformation(
                h,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            ))?;
        }
        let mut bytes = 0;
        InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut bytes);
        ensure!(bytes != 0);
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let ptr = storage.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(ptr, 2, 0, &mut bytes))?;
        let attrs = Attributes(ptr);
        check(UpdateProcThreadAttribute(
            attrs.0,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            (&raw const caps).cast(),
            size_of_val(&caps),
            null_mut(),
            null(),
        ))?;
        check(UpdateProcThreadAttribute(
            attrs.0,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            handles.as_ptr().cast(),
            size_of_val(&handles),
            null_mut(),
            null(),
        ))?;

        let raw_job = CreateJobObjectW(null(), null());
        if raw_job.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let job = OwnedHandle::from_raw_handle(raw_job);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = 1 << 30;
        check(SetInformationJobObject(
            raw_job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        ))?;

        let mut si = STARTUPINFOEXW::default();
        si.StartupInfo.cb = size_of_val(&si) as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        si.StartupInfo.hStdInput = handles[0];
        si.StartupInfo.hStdOutput = handles[1];
        si.StartupInfo.hStdError = handles[1];
        si.lpAttributeList = attrs.0;
        let mut pi = PROCESS_INFORMATION::default();
        let mut command = wide("secure-zip.exe --worker");
        let system = std::env::var("SystemRoot")?;
        // AppContainer setup also reads profile and temporary-directory
        // variables from the *child* environment. Keep an explicit allowlist.
        let mut env = Vec::new();
        for key in [
            "APPDATA",
            "LOCALAPPDATA",
            "SystemDrive",
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "windir",
        ] {
            if let Some(value) = std::env::var_os(key) {
                env.extend(format!("{key}=").encode_utf16());
                env.extend(wide(value));
            }
        }
        env.push(0u16);
        check(CreateProcessW(
            wide(&exe).as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            CREATE_NO_WINDOW
                | CREATE_SUSPENDED
                | EXTENDED_STARTUPINFO_PRESENT
                | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            wide(&system).as_ptr(),
            &si.StartupInfo,
            &mut pi,
        ))
        .context("AppContainer 프로세스 시작 오류")?;
        let process = OwnedHandle::from_raw_handle(pi.hProcess);
        let thread = OwnedHandle::from_raw_handle(pi.hThread);
        if AssignProcessToJobObject(raw_job, pi.hProcess) == 0
            || ResumeThread(thread.as_raw_handle()) == u32::MAX
        {
            let e = io::Error::last_os_error();
            TerminateProcess(pi.hProcess, 1);
            return Err(e.into());
        }
        let name = std::mem::take(&mut profile.name);
        FreeSid(profile.sid);
        std::mem::forget(profile);
        Ok(Child {
            process,
            job,
            profile: name,
        })
    }
}

pub fn watch(child: Child, cancel: Receiver<()>, progress: crate::broker::Progress) -> Result<i32> {
    let mut expired = progress.watchdog();
    loop {
        unsafe {
            match WaitForSingleObject(child.process.as_raw_handle(), 20) {
                WAIT_OBJECT_0 => {
                    let mut status = 0;
                    check(GetExitCodeProcess(
                        child.process.as_raw_handle(),
                        &mut status,
                    ))?;
                    return Ok(status as i32);
                }
                WAIT_TIMEOUT => {}
                _ => return Err(io::Error::last_os_error().into()),
            }
        }
        if expired() || cancel.try_recv().is_ok() {
            return Ok(-1);
        }
    }
}

pub fn available(path: &Path) -> io::Result<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut space = 0;
    unsafe {
        check(GetDiskFreeSpaceExW(
            wide(path).as_ptr(),
            &mut space,
            null_mut(),
            null_mut(),
        ))?;
    }
    Ok(space)
}

fn zone(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(":Zone.Identifier");
    name.into()
}

pub fn has_zone(path: &Path) -> io::Result<bool> {
    match std::fs::File::open(zone(path)) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound || e.raw_os_error() == Some(123) => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn mark_download(path: &Path) -> io::Result<()> {
    std::fs::write(zone(path), b"[ZoneTransfer]\r\nZoneId=3\r\n")
}
