use crate::{BUFFER, Format, Options, paths, space};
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

struct Item {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
}

fn collect(
    folder: &Path,
    prefix: &str,
    tree: &mut paths::Tree,
    items: &mut Vec<Item>,
) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let leaf = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("UTF-8 파일 이름이 필요합니다."))?;
        let name = format!("{prefix}{leaf}");
        let meta = paths::regular(&path)?;
        let dir = meta.is_dir();
        tree.insert(&name, dir)?;
        let size = if dir { 0 } else { meta.len() };
        if dir {
            collect(&path, &format!("{name}/"), tree, items)?;
        }
        items.push(Item {
            path,
            name,
            dir,
            size,
        });
    }
    Ok(())
}

fn zip(path: &Path, items: &[Item], pass: &str) -> Result<()> {
    let mut writer = ZipWriter::new(BufWriter::with_capacity(BUFFER, File::create_new(path)?));
    let mut file_opts = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(3));
    if !pass.is_empty() {
        file_opts = file_opts.with_aes_encryption(AesMode::Aes256, pass);
    }
    for item in items {
        if item.dir {
            writer.add_directory(&item.name, SimpleFileOptions::default())?;
        } else {
            writer.start_file(&item.name, file_opts.large_file(item.size >= 0xffff_0000))?;
            let mut file = paths::open_input(&item.path)?;
            ensure!(
                io::copy(&mut file, &mut writer)? == item.size,
                "압축 도중 원본 파일이 변경되었습니다."
            );
        }
    }
    writer.finish()?.flush()?;
    Ok(())
}

fn seven(path: &Path, items: &[Item], pass: &str) -> Result<()> {
    let mut writer = ArchiveWriter::new(BufWriter::with_capacity(BUFFER, File::create_new(path)?))?;
    let mut methods = Vec::new();
    if !pass.is_empty() {
        methods.push(AesEncoderOptions::new(pass.into()).into());
    }
    methods.push(Lzma2Options::from_level(2).into());
    writer.set_content_methods(methods);
    for item in items.iter().filter(|item| item.dir) {
        writer.push_archive_entry(ArchiveEntry::new_directory(&item.name), None::<File>)?;
    }
    // Amortize dictionary initialization and password derivation over small files.
    let files: Vec<_> = items.iter().filter(|item| !item.dir).collect();
    for batch in files.chunks(64) {
        let mut entries = Vec::with_capacity(batch.len());
        let mut readers = Vec::with_capacity(batch.len());
        for item in batch {
            let file = paths::open_input(&item.path)?;
            ensure!(
                file.metadata()?.len() == item.size,
                "압축 도중 원본 파일이 변경되었습니다."
            );
            entries.push(ArchiveEntry::new_file(&item.name));
            readers.push(SourceReader::new(BufReader::with_capacity(32768, file)));
        }
        writer.push_archive_entries(entries, readers)?;
    }
    writer.finish()?.flush()?;
    Ok(())
}

fn rar(path: &Path, items: &[Item], pass: &str) -> Result<()> {
    let mut builder = rars::Builder::new(rars::ArchiveVersion::Rar50).compression_level(Some(2));
    if !pass.is_empty() {
        builder = builder
            .password(Some(pass.as_bytes().to_vec()))
            .header_encryption(true);
    }
    for item in items {
        if item.dir {
            builder.add_directory(item.name.as_bytes().to_vec(), None, None)?;
        } else {
            builder.add_path(&item.path, item.name.as_bytes())?;
        }
    }
    builder.write_to_path(path, None)?;
    Ok(())
}

pub fn create(folder: &Path, opts: Options) -> Result<PathBuf> {
    ensure!(folder.is_dir(), "압축할 폴더를 선택하세요.");
    let parent = folder
        .parent()
        .context("최상위 폴더는 압축할 수 없습니다.")?;
    let base = folder
        .file_name()
        .and_then(|n| n.to_str())
        .context("폴더 이름을 확인하세요.")?;
    paths::validate(base)?;
    let mut items = vec![];
    collect(folder, "", &mut paths::Tree::default(), &mut items)?;
    items.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if opts.format == Format::Zip && !opts.password.is_empty() {
        ensure!(
            items.iter().any(|f| !f.dir),
            "빈 폴더만 있는 ZIP에는 암호를 적용할 수 없습니다."
        );
    }
    let tmp = paths::staging(parent)?;
    let path = tmp.path().join("archive");
    match opts.format {
        Format::Zip => zip(&path, &items, &opts.password)?,
        Format::Seven => seven(&path, &items, &opts.password)?,
        Format::Rar => rar(&path, &items, &opts.password)?,
    }
    if let Some(size) = opts.split {
        split(&path, parent, base, size)
    } else {
        paths::publish(&path, parent, base, &format!(".{}", opts.format.ext()))
    }
}

// Publish .001 last so the shell only offers extraction on complete sets.
fn split(path: &Path, parent: &Path, base: &str, size: u64) -> Result<PathBuf> {
    let mut input = File::open(path)?;
    let len = input.metadata()?.len();
    space::require(parent, len)?;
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
    for index in 1..=9999 {
        let dest = |i| paths::candidate(parent, base, &format!(".7z.{i:03}"), index);
        if (1..=count + 1).any(|i| dest(i).symlink_metadata().is_ok()) {
            continue;
        }
        for i in (1..=count).rev() {
            if let Err(error) = crate::platform::move_new(&part(i), &dest(i)) {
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
