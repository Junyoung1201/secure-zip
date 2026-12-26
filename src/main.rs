#![cfg_attr(windows, windows_subsystem = "windows")]

mod broker;
mod pack;
mod paths;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
mod space;
mod ui;
mod worker;

use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    io::{self, BufRead},
    path::Path,
};
use zeroize::Zeroizing;

const MAX_ENTRIES: usize = 100_000;
const SIZE_OVERFLOW: i32 = 12;
const MAX_NAME: usize = 4096;
const MAX_PASSWORD: usize = 1024;
const BUFFER: usize = 128 * 1024;
const PASSWORD_REQUIRED: i32 = 10;
const ISOLATION_FAILED: i32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Zip,
    Seven,
    Rar,
}

impl Format {
    fn parse(ext: &str) -> Result<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "zip" => Ok(Self::Zip),
            "7z" => Ok(Self::Seven),
            "rar" => Ok(Self::Rar),
            _ => bail!("ZIP, 7z, RAR 파일만 지원합니다."),
        }
    }
    fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Seven => "7z",
            Self::Rar => "rar",
        }
    }
}

struct Options {
    format: Format,
    split: Option<u64>,
    password: Zeroizing<String>,
}

fn password(text: &str) -> Result<Zeroizing<String>> {
    ensure!(
        text.len() <= MAX_PASSWORD && !text.contains(['\0', '\r', '\n']),
        "암호는 한 줄로 1,024바이트까지 입력할 수 있습니다."
    );
    Ok(Zeroizing::new(text.to_owned()))
}

fn run(args: &[String], gui: bool) -> Result<()> {
    ensure!(
        args.len() >= 2,
        "사용법: secure-zip extract <파일> 또는 secure-zip pack <폴더> [zip|7z|rar] [--split-mib N] [--password-stdin]"
    );
    paths::regular(Path::new(&args[1]))?;
    let source = Path::new(&args[1])
        .canonicalize()
        .context("선택한 경로를 찾을 수 없습니다.")?;
    let mut flags = args[2..].iter();
    let format = if args[0] == "pack" && !gui {
        Some(Format::parse(
            flags.next().context("압축 형식을 지정하세요.")?,
        )?)
    } else {
        None
    };
    let mut split = None;
    let mut pass = password("")?;
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--password-stdin" if !gui => {
                let mut line = Zeroizing::new(String::new());
                io::stdin().lock().read_line(&mut line)?;
                pass = password(line.trim_end_matches(['\r', '\n']))?;
                ensure!(!pass.is_empty(), "암호를 입력하세요.");
            }
            "--split-mib" if format == Some(Format::Seven) => {
                let mib = flags
                    .next()
                    .context("분할 크기가 필요합니다.")?
                    .parse::<u64>()?;
                ensure!(
                    (1..=32768).contains(&mib),
                    "분할 크기는 1~32,768 MiB입니다."
                );
                split = Some(mib << 20);
            }
            _ => bail!("지원하지 않는 옵션입니다."),
        }
    }
    let result = match args[0].as_str() {
        "pack" => {
            let opts = if let Some(format) = format {
                Options {
                    format,
                    split,
                    password: pass,
                }
            } else if let Some(value) = ui::options()? {
                value
            } else {
                return Ok(());
            };
            pack::create(&source, opts)?
        }
        "extract" => match broker::extract(&source, &pass)? {
            Some(path) => path,
            None if gui => {
                let Some(secret) = ui::unlock()? else {
                    return Ok(());
                };
                broker::extract(&source, &secret)?.context("암호를 확인하세요.")?
            }
            None => bail!("암호가 필요합니다. --password-stdin 옵션을 사용하세요."),
        },
        _ => bail!("pack 또는 extract 명령을 선택하세요."),
    };
    if !gui {
        println!("{}", result.display());
    }
    Ok(())
}

fn main() {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::umask(0o077);
    }
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--worker") {
        std::process::exit(worker::run());
    }
    let gui = args.first().is_some_and(|arg| arg == "--gui");
    if gui {
        args.remove(0);
    }
    if let Err(error) = run(&args, gui) {
        let message = space::message(&error);
        if gui {
            ui::error(&message);
        } else {
            eprintln!("{message}");
        }
        std::process::exit(1);
    }
}
