// UI helpers are embedded, invoked without a shell or user-supplied command
// text. Passwords return over a private pipe, never on the command line.
use crate::{Format, Options, password};
use anyhow::{Context, Result, ensure};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};
use zeroize::Zeroizing;

fn command(mode: &str) -> Result<Command> {
    #[cfg(target_os = "linux")]
    let command = {
        let mut cmd = Command::new("/usr/bin/python3");
        cmd.args(["-I", "-c", include_str!("../ui/gtk.py"), mode]);
        cmd
    };
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let system =
            std::path::PathBuf::from(std::env::var_os("SystemRoot").context("Windows 경로 오류")?)
                .join("System32");
        let mut cmd = Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"));
        cmd.current_dir(system)
            .creation_flags(0x08000000)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-STA",
                "-Command",
            ])
            .arg(format!(
                "$mode = '{mode}'\n{}",
                include_str!("../ui/windows.ps1")
            ));
        cmd
    };
    Ok(command)
}

// Send only numeric progress and fixed labels. Cancellation travels back over
// a separate pipe so it can interrupt the decoder even while it is blocked.
pub fn progress(job: &crate::Progress, stop: Receiver<()>) {
    let Ok(mut command) = command("progress") else {
        return;
    };
    let Ok(mut child) = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    thread::scope(|scope| {
        scope.spawn(move || {
            let mut byte = [0];
            if output.read_exact(&mut byte).is_ok() && byte == *b"C" {
                job.cancel();
            }
        });
        // A stalled window must not keep the job alive with a full pipe.
        let (finish, end) = mpsc::channel::<()>();
        scope.spawn(move || {
            let mut last = None;
            loop {
                let status = job.snapshot();
                if last.as_ref() != Some(&status) {
                    if writeln!(input, "{}\t{}", status.0, status.1).is_err() {
                        return;
                    }
                    last = Some(status);
                }
                if end.recv_timeout(Duration::from_millis(100)) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        let _ = stop.recv();
        drop(finish);
        // Allow the helper to close on EOF, even if it is still starting up.
        for _ in 0..50 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

fn dialog(count: usize) -> Result<Option<Zeroizing<String>>> {
    let response = command(if count > 0 { "pack" } else { "unlock" })?
        .env("SECURE_ZIP_COUNT", count.to_string())
        .output()
        .context("입력 창을 열 수 없습니다.")?;
    ensure!(
        response.status.success(),
        "입력 창을 열 수 없습니다. GUI 실행 환경을 확인하세요."
    );
    let text = Zeroizing::new(
        String::from_utf8(response.stdout)
            .map_err(|_| anyhow::anyhow!("입력 인코딩 오류입니다."))?,
    );
    Ok((!text.is_empty()).then_some(text))
}

pub fn options(count: usize) -> Result<Option<Options>> {
    let Some(text) = dialog(count)? else {
        return Ok(None);
    };
    let mut lines = text.splitn(3, '\n');
    let format = Format::parse(lines.next().unwrap_or(""))?;
    let size = lines.next().context("분할 크기 오류")?.parse::<u64>()?;
    ensure!(
        size == 0 || (format == Format::Seven && size <= 32768),
        "분할 크기를 확인하세요."
    );
    let password = password(lines.next().context("입력 오류")?)?;
    Ok(Some(Options {
        format,
        split: (size != 0).then_some(size << 20),
        password,
    }))
}

pub fn unlock() -> Result<Option<Zeroizing<String>>> {
    dialog(0)?.map(|s| password(&s)).transpose()
}

pub fn error(text: &str) {
    #[cfg(target_os = "linux")]
    let _ = Command::new("/usr/bin/zenity")
        .args([
            "--error",
            "--no-markup",
            "--title=Secure Zip",
            "--width=340",
            "--text",
            text,
        ])
        .status();
    #[cfg(windows)]
    unsafe {
        use crate::platform::wide;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("Secure Zip").as_ptr(),
            MB_ICONERROR,
        );
    }
}
