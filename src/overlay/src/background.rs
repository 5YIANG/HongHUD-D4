use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Ticket {
    generation: u64,
    latest: Arc<AtomicU64>,
}

impl Ticket {
    pub fn cancelled(&self) -> bool {
        self.generation != self.latest.load(Ordering::Relaxed)
    }
}

type Work<T> = Box<dyn FnOnce(&Ticket) -> T + Send>;

/// At most one job is owned by the worker. Invalidating never waits for it.
pub struct Background<T> {
    jobs: SyncSender<(Ticket, Work<T>)>,
    replies: Receiver<(Ticket, Option<T>)>,
    latest: Arc<AtomicU64>,
    running: bool,
    stopped: bool,
}

impl<T: Send + 'static> Background<T> {
    pub fn new(name: &str) -> std::io::Result<Self> {
        let (jobs, input) = mpsc::sync_channel::<(Ticket, Work<T>)>(1);
        let (output, replies) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                lower_priority();
                for (ticket, work) in input {
                    let result = (!ticket.cancelled()).then(|| work(&ticket));
                    if output.send((ticket, result)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            jobs,
            replies,
            latest: Arc::new(AtomicU64::new(0)),
            running: false,
            stopped: false,
        })
    }

    pub fn invalidate(&mut self) {
        self.latest.fetch_add(1, Ordering::Relaxed);
    }

    pub fn poll(&mut self) -> Option<T> {
        match self.replies.try_recv() {
            Ok((ticket, result)) => {
                self.running = false;
                if !ticket.cancelled() {
                    return result;
                }
                crate::telemetry::count("search_discarded");
            }
            Err(TryRecvError::Disconnected) => self.stopped = true,
            Err(TryRecvError::Empty) => {}
        }
        None
    }

    pub fn ready(&self) -> bool {
        !self.running && !self.stopped
    }

    pub fn submit(&mut self, work: impl FnOnce(&Ticket) -> T + Send + 'static) {
        debug_assert!(self.ready());
        self.invalidate();
        let ticket = Ticket {
            generation: self.latest.load(Ordering::Relaxed),
            latest: Arc::clone(&self.latest),
        };
        self.running = self.jobs.try_send((ticket, Box::new(work))).is_ok();
        self.stopped = !self.running;
    }
}

impl<T> Drop for Background<T> {
    fn drop(&mut self) {
        self.latest.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn lower_priority() -> bool {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL).is_ok() }
}

#[derive(Default)]
pub struct SearchBackoff {
    delay: Duration,
    until: Option<Instant>,
}

impl SearchBackoff {
    pub fn ready(&self, now: Instant) -> bool {
        self.until.is_none_or(|time| now >= time)
    }

    pub fn failed(&mut self, now: Instant) {
        self.delay = (self.delay * 2).clamp(Duration::from_millis(120), Duration::from_millis(960));
        self.until = Some(now + self.delay);
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_backoff_doubles_caps_and_resets_immediately() {
        let now = Instant::now();
        let mut backoff = SearchBackoff::default();
        assert!(backoff.ready(now));
        for delay in [120, 240, 480, 960, 960] {
            backoff.failed(now);
            assert!(!backoff.ready(now + Duration::from_millis(delay - 1)));
            assert!(backoff.ready(now + Duration::from_millis(delay)));
        }
        backoff.reset();
        assert!(backoff.ready(now));
        backoff.failed(now);
        assert!(backoff.ready(now + Duration::from_millis(120)));
    }

    #[test]
    fn invalidated_work_cannot_publish_after_a_reset() {
        let (started, entered) = mpsc::channel();
        let (finish, blocking) = mpsc::channel();
        let mut worker = Background::new("generation-test").unwrap();
        worker.submit(move |ticket| {
            started.send(()).unwrap();
            blocking.recv().unwrap();
            assert!(ticket.cancelled());
            7
        });
        entered.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.invalidate();
        assert!(worker.poll().is_none());
        assert!(!worker.ready());
        finish.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !worker.ready() {
            assert!(worker.poll().is_none());
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        worker.submit(|ticket| {
            assert!(!ticket.cancelled());
            42
        });
        let (ticket, result) = worker.replies.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!ticket.cancelled());
        assert_eq!(result, Some(42));
    }
}
