use crate::{BUFFER, Format, Options, Progress, paths, space};
use anyhow::{Context, Result, bail, ensure};
use sevenz_rust2::{
    ArchiveEntry, ArchiveWriter, SourceReader,
    encoder_options::{AesEncoderOptions, Lzma2Options},
};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};
use zip::{AesMode, ZipWriter, write::SimpleFileOptions};

struct Input<'a, R>(R, &'a Progress);

impl<R: Read> Read for Input<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.1.check()?;
        let n = self.0.read(buf)?;
        self.1.advance(n);
        Ok(n)
    }
}

impl rars::WriteProgress for Progress {
    fn report(&self, event: rars::WriteProgressEvent<'_>) {
        if let rars::WriteProgressEvent::Advanced {
            operation: rars::WriteOperation::Compression,
            completed_bytes,
            ..
        } = event
        {
            self.record(completed_bytes);
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled()
    }
}

struct Item {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
}

// Only a lone folder is flattened. In a selection, each top-level name
// belongs to the archive and is checked against the same portable name tree.
fn collect(
    path: PathBuf,
    prefix: &str,
    flatten: bool,
    tree: &mut paths::Tree,
    items: &mut Vec<Item>,
    progress: &Progress,
) -> Result<()> {
    progress.check()?;
    let meta = paths::regular(&path)?;
    let dir = meta.is_dir();
    ensure!(!flatten || dir, "압축 도중 원본 폴더가 변경되었습니다.");
    let leaf = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("UTF-8 파일 이름이 필요합니다.")?;
    let name = format!("{prefix}{leaf}");
    if !flatten {
        tree.insert(&name, dir)?;
    }
    if dir {
        let prefix = if flatten {
            String::new()
        } else {
            format!("{name}/")
        };
        for entry in fs::read_dir(&path)? {
            collect(entry?.path(), &prefix, false, tree, items, progress)?;
        }
    }
    if !flatten {
        items.push(Item {
            path,
            name,
            dir,
            size: if dir { 0 } else { meta.len() },
        });
    }
    Ok(())
}

fn zip(path: &Path, items: &[Item], pass: &str, progress: &Progress) -> Result<()> {
    let mut writer = ZipWriter::new(BufWriter::with_capacity(BUFFER, File::create_new(path)?));
    let mut file_opts = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(3));
    if !pass.is_empty() {
        file_opts = file_opts.with_aes_encryption(AesMode::Aes256, pass);
    }
    for item in items {
        progress.check()?;
        if item.dir {
            writer.add_directory(&item.name, SimpleFileOptions::default())?;
        } else {
            writer.start_file(&item.name, file_opts.large_file(item.size >= 0xffff_0000))?;
            let mut file = Input(paths::open_input(&item.path)?, progress);
            ensure!(
                io::copy(&mut file, &mut writer)? == item.size,
                "압축 도중 원본 파일이 변경되었습니다."
            );
        }
    }
    writer.finish()?.flush()?;
    Ok(())
}

fn seven(path: &Path, items: &[Item], pass: &str, progress: &Progress) -> Result<()> {
    let mut writer = ArchiveWriter::new(BufWriter::with_capacity(BUFFER, File::create_new(path)?))?;
    let mut methods = Vec::new();
    if !pass.is_empty() {
        methods.push(AesEncoderOptions::new(pass.into()).into());
    }
    methods.push(Lzma2Options::from_level(2).into());
    writer.set_content_methods(methods);
    for item in items.iter().filter(|item| item.dir) {
        progress.check()?;
        writer.push_archive_entry(ArchiveEntry::new_directory(&item.name), None::<File>)?;
    }
    // Amortize dictionary initialization and password derivation over small files.
    let files: Vec<_> = items.iter().filter(|item| !item.dir).collect();
    for batch in files.chunks(64) {
        let mut entries = Vec::with_capacity(batch.len());
        let mut readers = Vec::with_capacity(batch.len());
        for item in batch {
            progress.check()?;
            let file = paths::open_input(&item.path)?;
            ensure!(
                file.metadata()?.len() == item.size,
                "압축 도중 원본 파일이 변경되었습니다."
            );
            entries.push(ArchiveEntry::new_file(&item.name));
            readers.push(SourceReader::new(BufReader::with_capacity(
                32768,
                Input(file, progress),
            )));
        }
        writer.push_archive_entries(entries, readers)?;
    }
    writer.finish()?.flush()?;
    Ok(())
}

fn rar(path: &Path, items: &[Item], pass: &str, progress: &Progress) -> Result<()> {
    let mut builder = rars::Builder::new(rars::ArchiveVersion::Rar50).compression_level(Some(2));
    if !pass.is_empty() {
        builder = builder
            .password(Some(pass.as_bytes().to_vec()))
            .header_encryption(true);
    }
    for item in items {
        progress.check()?;
        if item.dir {
            builder.add_directory(item.name.as_bytes().to_vec(), None, None)?;
        } else {
            builder.add_path(&item.path, item.name.as_bytes())?;
        }
    }
    builder.write_to_path(path, Some(progress))?;
    Ok(())
}

pub fn create(sources: &[String], opts: Options, progress: &Progress) -> Result<PathBuf> {
    progress.begin("파일 목록 확인 중", 0);
    ensure!(
        !sources.is_empty() && sources.len() <= crate::MAX_ENTRIES,
        "압축할 파일이나 폴더를 1~100,000개 선택하세요."
    );
    let mut selected = Vec::with_capacity(sources.len());
    for source in sources {
        progress.check()?;
        let source = Path::new(source);
        paths::regular(source)?;
        let path = source
            .canonicalize()
            .context("선택한 경로를 찾을 수 없습니다.")?;
        ensure!(path.parent().is_some(), "최상위 폴더는 압축할 수 없습니다.");
        selected.push(path);
    }
    // A search result can include both a directory and one of its children.
    // Reject such a selection instead of storing the child twice.
    if selected.len() > 1 {
        let roots: std::collections::HashSet<_> = selected.iter().map(PathBuf::as_path).collect();
        for path in &selected {
            ensure!(
                !path.ancestors().skip(1).any(|p| roots.contains(p)),
                "폴더와 그 안의 항목을 동시에 선택할 수 없습니다."
            );
        }
    }
    let first = &selected[0];
    let parent = first.parent().unwrap();
    let flatten = selected.len() == 1 && first.is_dir();
    let base = if selected.len() > 1 {
        "압축 파일"
    } else if flatten {
        first
            .file_name()
            .and_then(|s| s.to_str())
            .context("폴더 이름을 확인하세요.")?
    } else {
        first
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| paths::validate(s).is_ok())
            .unwrap_or("압축 파일")
    };
    paths::validate(base)?;
    let mut items = vec![];
    let mut tree = paths::Tree::default();
    for path in &selected {
        collect(path.clone(), "", flatten, &mut tree, &mut items, progress)?;
    }
    items.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if opts.format == Format::Zip && !opts.password.is_empty() {
        ensure!(
            items.iter().any(|f| !f.dir),
            "빈 폴더만 있는 ZIP에는 암호를 적용할 수 없습니다."
        );
    }
    progress.check()?;
    let total = items
        .iter()
        .try_fold(0u64, |n, item| n.checked_add(item.size))
        .context("원본 파일의 전체 크기가 너무 큽니다.")?;
    progress.begin("압축 중", total);
    let tmp = paths::staging(parent)?;
    let path = tmp.path().join("archive");
    match opts.format {
        Format::Zip => zip(&path, &items, &opts.password, progress)?,
        Format::Seven => seven(&path, &items, &opts.password, progress)?,
        Format::Rar => rar(&path, &items, &opts.password, progress)?,
    }
    if let Some(size) = opts.split {
        split(&path, parent, base, size, progress)
    } else {
        paths::publish(
            &path,
            parent,
            base,
            &format!(".{}", opts.format.ext()),
            progress,
        )
    }
}

// Publish .001 last so the shell only offers extraction on complete sets.
fn split(
    path: &Path,
    parent: &Path,
    base: &str,
    size: u64,
    progress: &Progress,
) -> Result<PathBuf> {
    progress.check()?;
    let input = File::open(path)?;
    let len = input.metadata()?.len();
    space::require(parent, len)?;
    progress.begin("분할 파일 만드는 중", len);
    let mut input = Input(input, progress);
    let count = len.div_ceil(size);
    ensure!(
        count <= 999,
        "분할 파일은 999개까지 생성할 수 있습니다. 분할 크기를 늘려 주세요."
    );
    let part = |i| path.with_extension(format!("{i:03}"));
    for i in 1..=count {
        let mut file = File::create_new(part(i))?;
        let n = io::copy(&mut Read::by_ref(&mut input).take(size), &mut file)?;
        ensure!(n == size.min(len - (i - 1) * size), "분할에 실패했습니다.");
    }
    'candidate: for index in 1..=9999 {
        let dest = |i| paths::candidate(parent, base, &format!(".7z.{i:03}"), index);
        for i in 1..=count + 1 {
            progress.check()?;
            if dest(i).symlink_metadata().is_ok() {
                continue 'candidate;
            }
        }
        for i in (1..=count).rev() {
            if let Err(error) = progress
                .check()
                .and_then(|_| crate::platform::move_new(&part(i), &dest(i)))
            {
                for j in i + 1..=count {
                    let _ = crate::platform::move_new(&dest(j), &part(j));
                }
                return Err(error.into());
            }
        }
        return Ok(dest(1));
    }
    bail!("같은 이름의 분할 파일이 너무 많습니다.")
}
