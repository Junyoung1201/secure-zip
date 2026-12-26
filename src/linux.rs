use anyhow::Result;
use std::{
    ffi::CString,
    io::{self, PipeReader, PipeWriter},
    os::unix::ffi::OsStrExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::Receiver,
    time::Duration,
};

pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    let code = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if code != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn spawn(input: PipeReader, output: PipeWriter) -> Result<Child> {
    Ok(Command::new(std::env::current_exe()?)
        .arg("--worker")
        .env_clear()
        .current_dir("/")
        .stdin(input)
        .stdout(output)
        .stderr(Stdio::null())
        .spawn()?)
}

pub fn watch(
    mut child: Child,
    cancel: Receiver<()>,
    progress: crate::broker::Progress,
) -> Result<i32> {
    let mut expired = progress.watchdog();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().unwrap_or(-1));
        }
        if expired() || cancel.recv_timeout(Duration::from_millis(20)).is_ok() {
            let _ = child.kill();
            child.wait()?;
            return Ok(-1);
        }
    }
}

// The decoder only needs its pipes, allocator, clocks and signal handling.
// Block all opens, directory operations, sockets, process creation and exec.
pub fn isolate() -> io::Result<()> {
    use libc::*;
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc00000b7;
    let instruction = |code: u16, jt: u8, jf: u8, k: u32| sock_filter { code, jt, jf, k };
    let mut bpf = vec![
        instruction(0x20, 0, 0, 4), // seccomp_data.arch
        instruction(0x15, 1, 0, ARCH),
        instruction(0x06, 0, 0, SECCOMP_RET_KILL_PROCESS),
        instruction(0x20, 0, 0, 0), // seccomp_data.nr
    ];
    for syscall in [
        SYS_read,
        SYS_write,
        SYS_readv,
        SYS_writev,
        SYS_close,
        SYS_exit,
        SYS_exit_group,
        SYS_rt_sigreturn,
        SYS_rt_sigaction,
        SYS_rt_sigprocmask,
        SYS_sigaltstack,
        SYS_futex,
        SYS_sched_yield,
        SYS_mmap,
        SYS_mremap,
        SYS_mprotect,
        SYS_munmap,
        SYS_madvise,
        SYS_brk,
        SYS_getrandom,
        SYS_clock_gettime,
        SYS_gettid,
        SYS_getpid,
        SYS_restart_syscall,
    ] {
        bpf.push(instruction(0x15, 0, 1, syscall as u32));
        bpf.push(instruction(0x06, 0, 0, SECCOMP_RET_ALLOW));
    }
    bpf.push(instruction(0x06, 0, 0, SECCOMP_RET_ERRNO | EPERM as u32));
    let filter = sock_fprog {
        len: bpf.len() as u16,
        filter: bpf.as_mut_ptr(),
    };
    unsafe {
        for (resource, limit) in [(RLIMIT_CORE, 0), (RLIMIT_AS, 1 << 30), (RLIMIT_FSIZE, 0)] {
            if setrlimit(
                resource,
                &rlimit {
                    rlim_cur: limit,
                    rlim_max: limit,
                },
            ) != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        if syscall(SYS_close_range, 3_u32, u32::MAX, 0_u32) != 0
            || prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) != 0
            || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
            || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &filter) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub fn available(path: &Path) -> io::Result<u64> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    unsafe {
        let mut info = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut info) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.f_bavail.saturating_mul(info.f_frsize))
    }
}

#[test]
fn decoder_cannot_open_files_or_sockets() {
    const MARKER: &str = "SECURE_ZIP_ISOLATION_TEST";
    if std::env::var_os(MARKER).is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "platform::decoder_cannot_open_files_or_sockets"])
            .env(MARKER, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    isolate().unwrap();
    let denied = std::fs::File::open("/").unwrap_err().raw_os_error() == Some(libc::EPERM)
        && std::os::unix::net::UnixStream::pair()
            .unwrap_err()
            .raw_os_error()
            == Some(libc::EPERM);
    std::process::exit(if denied { 0 } else { 1 });
}
