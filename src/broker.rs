use crate::{
    BUFFER, Format, ISOLATION_FAILED, MAX_NAME, PASSWORD_REQUIRED, SIZE_OVERFLOW, paths, platform,
    space,
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

// Refresh the 15-minute watchdog only after material output, never on
// read requests. An endless stream of reads cannot keep a stalled codec alive.
#[derive(Clone, Default)]
pub struct Progress(Arc<AtomicU64>);
impl Progress {
    fn record(&self, bytes: u64) {
        self.0.store(bytes >> 20, Ordering::Relaxed);
    }
    pub fn watchdog(self) -> impl FnMut() -> bool {
        let mut last = 0;
        let mut changed = Instant::now();
        move || {
            let now = self.0.load(Ordering::Relaxed);
            if now > last {
                last = now;
                changed = Instant::now();
            }
            changed.elapsed() >= Duration::from_secs(900)
        }
    }
}

struct Volumes {
    #[cfg(windows)]
    source: PathBuf,
    files: Vec<(u64, File)>,
    len: u64,
}
impl Volumes {
    fn open(path: &Path, split: bool) -> Result<Self> {
        let mut files = Vec::new();
        let mut len = 0u64;
        for index in 1..=999 {
            let part = if split {
                path.with_extension(format!("{index:03}"))
            } else {
                path.to_owned()
            };
            if index > 1 && !part.try_exists()? {
                break;
            }
            let file = paths::open_input(&part)?;
            let size = file.metadata()?.len();
            ensure!(size > 0, "빈 압축 파일입니다.");
            files.push((len, file));
            len = len.checked_add(size).context("압축 파일이 너무 큽니다.")?;
            if !split {
                break;
            }
        }
        Ok(Self {
            #[cfg(windows)]
            source: path.to_owned(),
            files,
            len,
        })
    }
    fn read_at(&mut self, mut offset: u64, mut output: &mut [u8]) -> Result<()> {
        ensure!(offset <= self.len && output.len() as u64 <= self.len - offset);
        while !output.is_empty() {
            let i = self.files.partition_point(|(start, _)| *start <= offset) - 1;
            let end = self.files.get(i + 1).map_or(self.len, |f| f.0);
            let (start, file) = &mut self.files[i];
            file.seek(SeekFrom::Start(offset - *start))?;
            let n = output.len().min((end - offset) as usize);
            file.read_exact(&mut output[..n])?;
            offset += n as u64;
            output = &mut output[n..];
        }
        Ok(())
    }
}

pub fn extract(source: &Path, pass: &str) -> Result<Option<PathBuf>> {
    let parent = source.parent().context("잘못된 경로입니다.")?;
    let split = source.extension().is_some_and(|ext| ext == "001");
    let path = if split {
        source.with_extension("")
    } else {
        source.to_owned()
    };
    let format = Format::parse(path.extension().and_then(|e| e.to_str()).unwrap_or(""))?;
    ensure!(
        !split || format == Format::Seven,
        "분할 7z의 첫 번째 파일을 선택하세요."
    );
    let base = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("파일 이름을 확인하세요.")?;
    paths::validate(base)?;
    let mut volumes = Volumes::open(source, split)?;
    let tmp = paths::staging(parent)?;
    let stage = tmp.path().join("output");
    fs::create_dir(&stage)?;
    let (input, mut tx) = io::pipe()?;
    let (rx, output) = io::pipe()?;
    let child = platform::spawn(input, output).context("격리 프로세스를 시작할 수 없습니다.")?;
    let (cancel, stop) = mpsc::channel();
    let progress = Progress::default();
    let monitor = progress.clone();
    let watcher = thread::spawn(move || platform::watch(child, stop, monitor));
    let result = (|| -> Result<bool> {
        write!(tx, "{:<3}", format.ext())?;
        tx.write_all(&volumes.len.to_le_bytes())?;
        tx.write_all(&(pass.len() as u16).to_le_bytes())?;
        tx.write_all(pass.as_bytes())?;
        serve(
            &mut volumes,
            &stage,
            BufReader::with_capacity(BUFFER, rx),
            &mut tx,
            &progress,
        )
    })();
    if result.is_err() {
        let _ = cancel.send(());
    }
    drop(tx);
    let status = watcher
        .join()
        .map_err(|_| anyhow::anyhow!("격리 프로세스 오류입니다."))??;
    if status == ISOLATION_FAILED {
        bail!("격리를 설정할 수 없어 압축 해제를 중단했습니다.");
    }
    if status == SIZE_OVERFLOW {
        bail!("{}", space::FULL);
    }
    let success = result?;
    if status == PASSWORD_REQUIRED && pass.is_empty() {
        return Ok(None);
    }
    ensure!(
        status == 0 && success,
        "압축 해제에 실패했습니다. 암호, 파일 손상, 지원 형식과 보안 제한을 확인하세요."
    );
    Ok(Some(paths::publish(&stage, parent, base, "")?))
}

fn u32_from(input: &mut impl Read) -> io::Result<usize> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

// The worker is untrusted. Only this broker may create output, using fresh
// regular files in a private tree. Never restore links, ACLs or executable bits.
fn serve(
    volumes: &mut Volumes,
    stage: &Path,
    mut rx: impl Read,
    tx: &mut impl Write,
    progress: &Progress,
) -> Result<bool> {
    let mut buf = vec![0; BUFFER];
    let mut tree = paths::Tree::default();
    let mut current: Option<BufWriter<File>> = None;
    let mut total = 0u64;
    let mut expected = None;
    let mut check_at = 16u64 << 20;
    let mut entries = 0usize;
    #[cfg(windows)]
    let marked = platform::has_zone(&volumes.source)?;
    let mut done = false;
    let mut tag = [0];
    while rx.read(&mut tag)? != 0 {
        ensure!(!done, "격리 프로세스 응답 오류입니다.");
        match tag[0] {
            b'R' => {
                let mut pos = [0; 8];
                rx.read_exact(&mut pos)?;
                let n = u32_from(&mut rx)?;
                ensure!((1..=BUFFER).contains(&n));
                volumes.read_at(u64::from_le_bytes(pos), &mut buf[..n])?;
                tx.write_all(&buf[..n])?;
            }
            b'T' if expected.is_none() => {
                let mut bytes = [0; 8];
                rx.read_exact(&mut bytes)?;
                let required = u64::from_le_bytes(bytes);
                space::require(stage, required)?;
                expected = Some(required);
            }
            b'F' | b'D' if expected.is_some() => {
                entries += 1;
                if entries.is_multiple_of(1024) {
                    space::require(stage, 0)?;
                }
                if let Some(mut file) = current.take() {
                    file.flush()?;
                }
                let n = u32_from(&mut rx)?;
                ensure!((1..=MAX_NAME).contains(&n));
                rx.read_exact(&mut buf[..n])?;
                let name = std::str::from_utf8(&buf[..n])?;
                let dir = tag[0] == b'D';
                tree.insert(name, dir)?;
                let path = stage.join(name.split('/').collect::<PathBuf>());
                if dir {
                    fs::create_dir_all(&path)?;
                } else {
                    fs::create_dir_all(path.parent().unwrap())?;
                    let file = File::create_new(&path)?;
                    #[cfg(windows)]
                    if marked {
                        platform::mark_download(&path)?;
                    }
                    current = Some(BufWriter::with_capacity(BUFFER, file));
                }
            }
            b'B' => {
                let n = u32_from(&mut rx)?;
                ensure!((1..=BUFFER).contains(&n));
                total = total.checked_add(n as u64).context(space::FULL)?;
                ensure!(
                    expected.is_some_and(|limit| total <= limit),
                    "압축 파일에 기록된 용량과 실제 크기가 다릅니다."
                );
                if total >= check_at {
                    space::require(stage, (expected.unwrap() - total).min(16 << 20) + n as u64)?;
                    check_at = total.saturating_add(16 << 20);
                }
                rx.read_exact(&mut buf[..n])?;
                current
                    .as_mut()
                    .context("잘못된 파일 데이터입니다.")?
                    .write_all(&buf[..n])?;
                progress.record(total);
            }
            b'S' => {
                ensure!(
                    Some(total) == expected,
                    "압축 파일에 기록된 용량과 실제 크기가 다릅니다."
                );
                if let Some(mut file) = current.take() {
                    file.flush()?;
                }
                space::require(stage, 0)?;
                done = true;
            }
            _ => bail!("격리 프로세스 응답 오류입니다."),
        }
    }
    Ok(done)
}
