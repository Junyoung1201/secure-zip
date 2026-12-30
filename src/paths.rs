use crate::{MAX_ENTRIES, MAX_NAME};
use anyhow::{Result, bail, ensure};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

pub fn regular(path: &Path) -> Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "재분석 지점은 허용되지 않습니다."
        );
    }
    ensure!(
        meta.is_file() || meta.is_dir(),
        "링크와 특수 파일은 지원하지 않습니다."
    );
    Ok(meta)
}

pub fn open_input(path: &Path) -> Result<File> {
    ensure!(regular(path)?.is_file(), "일반 파일만 읽을 수 있습니다.");
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    ensure!(file.metadata()?.is_file(), "일반 파일만 읽을 수 있습니다.");
    Ok(file)
}

// Enforce the same portable names on both systems. Never pass an archive path
// to the OS until every component has been validated.
pub fn validate(name: &str) -> Result<()> {
    ensure!(
        name.len() <= MAX_NAME && name.split('/').count() <= 64,
        "파일 경로가 너무 깁니다."
    );
    for part in name.split('/') {
        let stem = part
            .split('.')
            .next()
            .unwrap()
            .trim_end()
            .to_ascii_uppercase();
        let device = matches!(
            stem.as_str(),
            "NUL" | "CON" | "AUX" | "PRN" | "CONIN$" | "CONOUT$" | "CLOCK$"
        ) || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|n| {
                n.chars().count() == 1
                    && n.contains([
                        '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
                    ])
            })
        });
        ensure!(
            !part.is_empty()
                && part.len() <= 255
                && !device
                && !part.ends_with(['.', ' '])
                && !part.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
                && !part.chars().any(|c| c.is_control()
                    || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')),
            "안전하지 않거나 호환되지 않는 파일 경로입니다."
        );
    }
    Ok(())
}

#[derive(Default)]
pub struct Tree {
    // Exact spelling, is directory, explicitly listed.
    nodes: HashMap<String, (String, bool, bool)>,
    name_bytes: usize,
}
impl Tree {
    pub fn insert(&mut self, name: &str, dir: bool) -> Result<()> {
        validate(name)?;
        let mut path = String::new();
        for part in name.split('/') {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(part);
            let explicit = path == name;
            let folder = !explicit || dir;
            let key = path.to_lowercase();
            if let Some((old, was_dir, listed)) = self.nodes.get_mut(&key) {
                ensure!(
                    *old == path && folder && *was_dir && !(explicit && *listed),
                    "중복되거나 충돌하는 경로입니다."
                );
                *listed |= explicit;
            } else {
                self.name_bytes += path.len();
                ensure!(
                    self.nodes.len() < MAX_ENTRIES && self.name_bytes <= 32 << 20,
                    "파일 수 또는 경로 용량 제한을 초과했습니다."
                );
                self.nodes.insert(key, (path.clone(), folder, explicit));
            }
        }
        Ok(())
    }
}

pub fn staging(parent: &Path) -> Result<tempfile::TempDir> {
    Ok(tempfile::Builder::new()
        .prefix(".secure-zip-")
        .tempdir_in(parent)?)
}

pub fn publish(
    src: &Path,
    parent: &Path,
    base: &str,
    suffix: &str,
    progress: &crate::Progress,
) -> Result<PathBuf> {
    for i in 1..=9999 {
        progress.check()?;
        let path = candidate(parent, base, suffix, i);
        match crate::platform::move_new(src, &path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    bail!("같은 이름의 파일이 너무 많습니다.")
}

pub fn candidate(parent: &Path, base: &str, suffix: &str, i: usize) -> PathBuf {
    let extra = if i == 1 {
        String::new()
    } else {
        format!(" ({i})")
    };
    parent.join(format!("{base}{extra}{suffix}"))
}
