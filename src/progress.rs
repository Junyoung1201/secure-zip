// One job per invocation. Keep progress reporting out of the codec and pipe
// hot paths. The UI samples the counters independently of the archive I/O.
use std::{
    io::{self, IsTerminal, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct Progress(Arc<State>);

#[derive(Default)]
struct State {
    cancelled: AtomicBool,
    bytes: AtomicU64,
    stage: Mutex<(&'static str, u64)>,
}

#[cfg(target_os = "linux")]
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

impl Progress {
    pub fn begin(&self, stage: &'static str, total: u64) {
        let mut current = self.0.stage.lock().unwrap();
        self.record(0);
        *current = (stage, total);
    }

    pub fn record(&self, bytes: u64) {
        self.0.bytes.store(bytes, Relaxed);
    }

    pub fn advance(&self, bytes: usize) {
        self.0.bytes.fetch_add(bytes as u64, Relaxed);
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        #[cfg(target_os = "linux")]
        if INTERRUPTED.load(Relaxed) {
            return true;
        }
        self.0.cancelled.load(Relaxed)
    }

    pub fn check(&self) -> io::Result<()> {
        if self.cancelled() {
            // Interrupted would make io::copy retry indefinitely.
            Err(io::Error::other("작업을 취소했습니다."))
        } else {
            Ok(())
        }
    }

    // Only material output resets the decoder watchdog, never read requests.
    pub fn watchdog(self) -> impl FnMut() -> bool {
        let mut last = 0;
        let mut changed = Instant::now();
        move || {
            let now = self.0.bytes.load(Relaxed) >> 20;
            if now > last {
                last = now;
                changed = Instant::now();
            }
            self.cancelled() || changed.elapsed() >= Duration::from_secs(900)
        }
    }

    pub fn snapshot(&self) -> (i32, String) {
        let stage = self.0.stage.lock().unwrap();
        let (label, total) = *stage;
        let done = self.0.bytes.load(Relaxed).min(total);
        if total == 0 {
            return (-1, label.to_owned());
        }
        let percent = (u128::from(done) * 100 / u128::from(total)) as i32;
        let (unit, divisor) = match total {
            0..1024 => return (percent, format!("{label}    {done} / {total} B")),
            1024..1_048_576 => ("KiB", 1024.0),
            1_048_576..1_073_741_824 => ("MiB", 1_048_576.0),
            _ => ("GiB", 1_073_741_824.0),
        };
        let detail = format!(
            "{label}    {:.1} / {:.1} {unit}",
            done as f64 / divisor,
            total as f64 / divisor
        );
        (percent, detail)
    }

    pub fn track<T>(&self, gui: bool, work: impl FnOnce() -> T) -> T {
        if !gui {
            #[cfg(target_os = "linux")]
            {
                extern "C" fn interrupt(_: libc::c_int) {
                    INTERRUPTED.store(true, Relaxed);
                }
                unsafe {
                    libc::signal(libc::SIGINT, interrupt as *const () as libc::sighandler_t);
                }
            }
            if !io::stderr().is_terminal() {
                return work();
            }
        }
        thread::scope(|scope| {
            let (finish, stop) = mpsc::channel();
            scope.spawn(move || {
                if stop.recv_timeout(Duration::from_millis(400)) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
                if gui {
                    crate::ui::progress(self, stop);
                } else {
                    self.terminal(stop);
                }
            });
            let result = work();
            drop(finish);
            result
        })
    }

    fn terminal(&self, stop: Receiver<()>) {
        let mut stderr = io::stderr();
        let mut finished = false;
        loop {
            let (percent, detail) = self.snapshot();
            let value = if percent < 0 {
                String::new()
            } else {
                format!("{percent}%")
            };
            let _ = write!(stderr, "\r{detail}  {value:<5}    ");
            let _ = stderr.flush();
            if finished {
                let _ = writeln!(stderr);
                return;
            }
            finished =
                stop.recv_timeout(Duration::from_millis(150)) != Err(RecvTimeoutError::Timeout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_reset_and_large_sizes_do_not_overflow() {
        let job = Progress::default();
        job.begin("준비", 0);
        assert_eq!(job.snapshot().0, -1);
        job.begin("압축", u64::MAX - 1);
        job.record(u64::MAX / 2);
        assert_eq!(job.snapshot().0, 50);
        job.begin("분할", 100);
        assert_eq!(job.snapshot().0, 0);
        job.advance(20);
        job.advance(30);
        assert_eq!(job.snapshot(), (50, "분할    50 / 100 B".to_owned()));
        job.record(100);
        assert_eq!(job.snapshot().0, 100);
    }

    #[test]
    fn cancellation_interrupts_decoder_and_prevents_publication() {
        let job = Progress::default();
        let mut expired = job.clone().watchdog();
        assert!(!expired());
        let tmp = tempfile::tempdir().unwrap();
        let input = tmp.path().join("staged");
        std::fs::write(&input, b"data").unwrap();
        job.cancel();
        assert!(expired());
        assert!(crate::paths::publish(&input, tmp.path(), "out", ".zip", &job).is_err());
        assert!(input.exists());
        assert!(!tmp.path().join("out.zip").exists());
    }
}
