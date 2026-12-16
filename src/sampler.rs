//! The slow readings, on their own thread. A process scan asks the kernel about every process, the
//! progress files are read from disk and the free space is asked of the volume: each is quick most
//! of the time, and none has a limit. So the loop that draws and takes keys never makes those
//! calls: it asks here, goes on, and takes the reading when there is one.
use crate::collect::{Collector, Snapshot};
use crate::config::Config;
use crate::model::{FULL_EVERY, track};
use crate::progress::{ProjectRuns, RunEvent, Tracker};
use crate::sys::{self, Fs};
use std::collections::HashMap;
use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// How often the free space is read (s).
const FS_EVERY: f64 = 10.0;

/// One data tick's readings.
#[derive(Default)]
pub struct Reading {
    pub snap: Snapshot,
    /// the projects' runs and what happened to them, when the progress files were read
    pub runs: Option<(HashMap<String, ProjectRuns>, Vec<RunEvent>)>,
    pub fs: Option<Fs>,
    /// how long it all took (wall ms)
    pub took_ms: f64,
}

/// The free space of the volume the user's files are on.
pub fn free_space() -> Fs {
    let fs = sys::statfs("/System/Volumes/Data");
    if fs.total == 0 { sys::statfs("/") } else { fs }
}

pub struct Sampler {
    ask: Sender<bool>,
    got: Receiver<Reading>,
    waiting: bool,
}

impl Sampler {
    pub fn start(cfg: &Config) -> io::Result<Self> {
        let (roots, progress) = (cfg.roots.clone(), cfg.progress.clone());
        Self::with(move || {
            let mut col = Collector::new(&roots);
            let mut tracker = Tracker::new(progress);
            let mut first = true;
            let mut fs_at: Option<Instant> = None;
            move |want_threads| {
                col.want_threads = want_threads;
                let snap = col.sample_capped(FULL_EVERY);
                let runs = (!snap.light).then(|| {
                    let ev = track(&mut tracker, &snap, first);
                    (tracker.projects.iter().map(|(k, p)| (k.clone(), p.shown())).collect(), ev)
                });
                first = false;
                let fs = fs_at.is_none_or(|t| t.elapsed().as_secs_f64() >= FS_EVERY).then(|| {
                    fs_at = Some(Instant::now());
                    free_space()
                });
                Reading { snap, runs, fs, took_ms: 0.0 }
            }
        })
    }

    /// `make` builds the reader, on the thread that will use it; the reader is told whether the
    /// view wants thread counts.
    fn with<R: FnMut(bool) -> Reading>(make: impl FnOnce() -> R + Send + 'static) -> io::Result<Self> {
        let (ask, asked) = channel();
        let (give, got) = channel();
        std::thread::Builder::new().name("rootop-sample".into()).spawn(move || {
            let mut read = make();
            while let Ok(want_threads) = asked.recv() {
                let t = Instant::now();
                let r = read(want_threads);
                if give.send(Reading { took_ms: t.elapsed().as_secs_f64() * 1e3, ..r }).is_err() {
                    break;
                }
            }
        })?;
        Ok(Sampler { ask, got, waiting: false })
    }

    /// Ask for a reading (one at a time: nothing happens while one is on its way).
    pub fn ask(&mut self, want_threads: bool) {
        self.waiting |= self.ask.send(want_threads).is_ok();
    }

    /// Is a reading on its way?
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// The reading, if it is there within `patience`. An error: the thread is gone.
    pub fn take(&mut self, patience: Duration) -> io::Result<Option<Reading>> {
        match self.got.recv_timeout(patience) {
            Ok(r) => {
                self.waiting = false;
                Ok(Some(r))
            }
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(io::Error::other("the thread that reads the machine stopped")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reading that hangs is never waited for, and arrives once it is done.
    #[test]
    fn a_reading_that_hangs_holds_nothing_up() {
        let (go, gate) = channel::<()>();
        let mut s = Sampler::with(move || {
            move |_| {
                gate.recv().unwrap();
                Reading::default()
            }
        })
        .unwrap();
        s.ask(false);
        assert!(s.waiting());
        assert!(s.take(Duration::ZERO).unwrap().is_none());
        assert!(s.take(Duration::from_millis(2)).unwrap().is_none());
        assert!(s.waiting(), "still on its way");
        go.send(()).unwrap();
        assert!(s.take(Duration::from_secs(20)).unwrap().is_some());
        assert!(!s.waiting());
    }

    /// A reader that dies ends the app with an error; the loop does not wait for it for ever.
    #[test]
    fn a_dead_reader_is_an_error() {
        let mut s = Sampler::with(|| |_| -> Reading { std::panic::resume_unwind(Box::new(())) }).unwrap();
        s.ask(false);
        assert!(s.take(Duration::from_secs(20)).is_err());
    }
}
