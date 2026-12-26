// The extraction limit follows available space on the destination volume.
// Never trust an archive's announced size as proof of how much it will write.
use crate::platform;
use anyhow::{Result, ensure};
use std::{io, path::Path};

pub const FULL: &str = "디스크 용량이 부족합니다.";
const RESERVE: u64 = 256 << 20;

pub fn require(path: &Path, needed: u64) -> Result<()> {
    check(platform::available(path)?, needed)
}

fn check(available: u64, needed: u64) -> Result<()> {
    ensure!(
        available >= RESERVE && needed <= available - RESERVE,
        "{FULL}"
    );
    Ok(())
}

pub fn message(error: &anyhow::Error) -> String {
    for cause in error.chain() {
        if let Some(e) = cause.downcast_ref::<io::Error>() {
            if matches!(
                e.kind(),
                io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
            ) {
                return FULL.to_owned();
            }
            #[cfg(windows)]
            if matches!(e.raw_os_error(), Some(39 | 112 | 1295 | 1816)) {
                return FULL.to_owned();
            }
        }
    }
    format!("{error:#}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_uses_64_bit_sizes_without_overflow() {
        for n in [0, 1 << 32, (32 << 30) + 1, 10 << 40, u64::MAX - RESERVE] {
            assert!(check(RESERVE + n, n).is_ok());
            assert_eq!(check(RESERVE + n - 1, n).unwrap_err().to_string(), FULL);
        }
        assert!(check(u64::MAX, u64::MAX).is_err());
    }

    #[test]
    fn nested_write_error_has_a_simple_message() {
        let error =
            anyhow::Error::new(io::Error::from(io::ErrorKind::StorageFull)).context("writing file");
        assert_eq!(message(&error), FULL);
    }
}
