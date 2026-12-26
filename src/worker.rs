// All parsing of untrusted archive bytes lives on this side of the pipe.
use crate::{
    BUFFER, Format, ISOLATION_FAILED, MAX_ENTRIES, MAX_NAME, MAX_PASSWORD, PASSWORD_REQUIRED,
    SIZE_OVERFLOW, platform,
};
use anyhow::{Result, bail, ensure};
use std::io::{self, Read, Seek, SeekFrom, Write};
use zeroize::Zeroizing;

pub fn run() -> i32 {
    if platform::isolate().is_err() {
        return ISOLATION_FAILED;
    }
    match decode() {
        Ok(()) => 0,
        Err(e) if e.is::<Locked>() => PASSWORD_REQUIRED,
        Err(e) if e.is::<std::num::TryFromIntError>() => SIZE_OVERFLOW,
        Err(_) => 1,
    }
}

#[derive(Debug)]
struct Locked;
impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("암호가 필요합니다.")
    }
}
impl std::error::Error for Locked {}

fn decode() -> Result<()> {
    let mut header = [0; 13];
    io::stdin().read_exact(&mut header)?;
    let format = Format::parse(std::str::from_utf8(&header[..3])?.trim_end())?;
    let len = u64::from_le_bytes(header[3..11].try_into()?);
    let n = u16::from_le_bytes([header[11], header[12]]) as usize;
    ensure!(n <= MAX_PASSWORD);
    let mut secret = Zeroizing::new(vec![0; n]);
    io::stdin().read_exact(&mut secret)?;
    let pass = std::str::from_utf8(&secret)?;
    let input = Source {
        len,
        pos: 0,
        start: 0,
        cache: Vec::new(),
    };
    match format {
        Format::Zip => unzip(input, pass)?,
        Format::Seven => seven(input, pass)?,
        Format::Rar => rar(input, pass)?,
    }
    io::stdout().write_all(b"S")?;
    io::stdout().flush()?;
    Ok(())
}

// Read-only seekable view of exactly the selected archive. No path or OS file
// handle for the input, its neighbours, or the destination is given to us.
struct Source {
    len: u64,
    pos: u64,
    start: u64,
    cache: Vec<u8>,
}
impl Seek for Source {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let pos = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.pos = pos;
        Ok(pos)
    }
}
impl Read for Source {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || out.is_empty() {
            return Ok(0);
        }
        if self.pos < self.start || self.pos - self.start >= self.cache.len() as u64 {
            self.start = self.pos;
            let n = (self.len - self.pos).min(BUFFER as u64) as usize;
            self.cache.resize(n, 0);
            let mut request = [0; 13];
            request[0] = b'R';
            request[1..9].copy_from_slice(&self.pos.to_le_bytes());
            request[9..].copy_from_slice(&(n as u32).to_le_bytes());
            let mut pipe = io::stdout().lock();
            pipe.write_all(&request)?;
            pipe.flush()?;
            io::stdin().read_exact(&mut self.cache)?;
        }
        let n = (&self.cache[(self.pos - self.start) as usize..]).read(out)?;
        self.pos += n as u64;
        Ok(n)
    }
}

struct Sink;
impl Sink {
    fn begin(name: &str, dir: bool) -> io::Result<Self> {
        let name = if dir {
            name.strip_suffix('/').unwrap_or(name)
        } else {
            name
        };
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut pipe = io::stdout().lock();
        pipe.write_all(if dir { b"D" } else { b"F" })?;
        pipe.write_all(&(name.len() as u32).to_le_bytes())?;
        pipe.write_all(name.as_bytes())?;
        Ok(Self)
    }
}
impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let n = data.len().min(BUFFER);
        let mut pipe = io::stdout().lock();
        pipe.write_all(b"B")?;
        pipe.write_all(&(n as u32).to_le_bytes())?;
        pipe.write_all(&data[..n])?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

fn announce(size: u128) -> Result<()> {
    let size = u64::try_from(size)?;
    let mut pipe = io::stdout().lock();
    pipe.write_all(b"T")?;
    pipe.write_all(&size.to_le_bytes())?;
    pipe.flush()?;
    Ok(())
}

fn unzip(input: Source, pass: &str) -> Result<()> {
    let mut archive = zip::ZipArchive::new(input)?;
    ensure!(!archive.has_duplicate_names() && archive.len() <= MAX_ENTRIES);
    let mut size = 0u128;
    for i in 0..archive.len() {
        let entry = archive.by_index_data(i)?;
        if entry.encrypted() && pass.is_empty() {
            bail!(Locked);
        }
        ensure!(
            !entry.is_symlink()
                && matches!(
                    entry.unix_mode().unwrap_or(0) & 0o170000,
                    0 | 0o040000 | 0o100000
                )
        );
        size += u128::from(entry.size());
    }
    announce(size)?;
    for i in 0..archive.len() {
        let mut file = archive.by_index_decrypt(i, pass.as_bytes())?;
        let mut sink = Sink::begin(&file.name()?, file.is_dir())?;
        ensure!(io::copy(&mut file, &mut sink)? == file.size());
    }
    Ok(())
}

fn seven(input: Source, pass: &str) -> Result<()> {
    let mut reader =
        match sevenz_rust2::ArchiveReader::new_with_memory_limit(input, pass.into(), 512 * 1024) {
            Err(sevenz_rust2::Error::PasswordRequired) => bail!(Locked),
            result => result?,
        };
    reader.set_thread_count(1);
    let archive = reader.archive();
    ensure!(archive.files.len() <= MAX_ENTRIES);
    let mut size = 0u128;
    for (i, f) in archive.files.iter().enumerate() {
        if pass.is_empty() && archive.is_file_encrypted(i) {
            bail!(Locked);
        }
        size += u128::from(f.size());
        let attr = f.windows_attributes();
        ensure!(
            !f.is_anti_item()
                && attr & 0x400 == 0
                && matches!((attr >> 16) & 0o170000, 0 | 0o040000 | 0o100000)
        );
    }
    announce(size)?;
    reader.for_each_entries(|f, stream| {
        let mut sink = Sink::begin(&f.name().replace('\\', "/"), f.is_directory())?;
        if io::copy(stream, &mut sink)? != f.size() {
            return Err(sevenz_rust2::Error::ChecksumVerificationFailed);
        }
        Ok(true)
    })?;
    Ok(())
}

fn rar(input: Source, pass: &str) -> Result<()> {
    let mut options = rars::ArchiveReadOptions::default();
    options.password = (!pass.is_empty()).then_some(pass.as_bytes());
    options.max_header_count = Some(MAX_ENTRIES as u64 + 16);
    options.max_header_bytes = Some(64 << 20);
    options.rar50_dictionary_size_limit = Some(512 << 20);
    options.threads = Some(1);
    let archive = match rars::ArchiveReader::read_reader_with_options(input, options) {
        Err(e) if e.kind() == rars::ErrorKind::PasswordRequired => bail!(Locked),
        result => result?,
    };
    let mut size = 0u128;
    for member in archive.members() {
        let meta = member.meta;
        if meta.is_encrypted && pass.is_empty() {
            bail!(Locked);
        }
        size += u128::from(meta.unpacked_size);
        ensure!(!meta.is_redirection && !meta.is_split_before && !meta.is_split_after);
    }
    announce(size)?;
    archive.extract_to_with_options(options, |entry| {
        let name = std::str::from_utf8(&entry.name)
            .map_err(|_| io::ErrorKind::InvalidData)
            .map_err(io::Error::from)?
            .replace('\\', "/");
        Ok(Box::new(Sink::begin(&name, entry.is_directory)?))
    })?;
    Ok(())
}
