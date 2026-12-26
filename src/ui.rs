// UI helpers are embedded, invoked without a shell or user-supplied command
// text. Passwords return over a private pipe, never on the command line.
use crate::{Format, Options, password};
use anyhow::{Context, Result, ensure};
use std::process::Command;
use zeroize::Zeroizing;

fn dialog(pack: bool) -> Result<Option<Zeroizing<String>>> {
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut cmd = Command::new("/usr/bin/python3");
        cmd.args([
            "-I",
            "-c",
            include_str!("../ui/gtk.py"),
            if pack { "pack" } else { "unlock" },
        ]);
        cmd
    };
    #[cfg(windows)]
    let mut command = {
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
                "$pack = ${}\n{}",
                if pack { "true" } else { "false" },
                include_str!("../ui/windows.ps1")
            ));
        cmd
    };
    let response = command.output().context("입력 창을 열 수 없습니다.")?;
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

pub fn options() -> Result<Option<Options>> {
    let Some(text) = dialog(true)? else {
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
    dialog(false)?.map(|s| password(&s)).transpose()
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
