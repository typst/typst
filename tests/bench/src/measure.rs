//! Memory accounting and child process measurement.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// A global allocator that wraps the system allocator and tracks the number of
/// live heap bytes and their peak.
///
/// Only the bytes requested from the allocator are counted, not allocator
/// overhead or fragmentation. Memory that does not go through the global
/// allocator (memory maps, thread stacks) is invisible here and shows up in
/// peak RSS only.
pub struct CountingAlloc;

/// Tracks live bytes and their peak.
struct Tracker {
    current: AtomicUsize,
    peak: AtomicUsize,
}

impl Tracker {
    const fn new() -> Self {
        Self {
            current: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        }
    }

    fn grow(&self, bytes: usize) {
        let now = self.current.fetch_add(bytes, Relaxed) + bytes;
        self.peak.fetch_max(now, Relaxed);
    }

    fn shrink(&self, bytes: usize) {
        self.current.fetch_sub(bytes, Relaxed);
    }

    fn resize(&self, old: usize, new: usize) {
        if new >= old {
            self.grow(new - old);
        } else {
            self.shrink(old - new);
        }
    }

    fn reset_peak(&self) {
        self.peak.store(self.current.load(Relaxed), Relaxed);
    }
}

static HEAP: Tracker = Tracker::new();

// SAFETY: Every call is forwarded unchanged to `System`; the bookkeeping only
// touches atomics and never allocates.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            HEAP.grow(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            HEAP.grow(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        HEAP.shrink(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new = unsafe { System.realloc(ptr, layout, new_size) };
        if !new.is_null() {
            HEAP.resize(layout.size(), new_size);
        }
        new
    }
}

/// The number of heap bytes currently live.
pub fn heap_current() -> u64 {
    HEAP.current.load(Relaxed) as u64
}

/// The maximum number of live heap bytes since the last [`reset_peak`].
pub fn heap_peak() -> u64 {
    HEAP.peak.load(Relaxed) as u64
}

/// Restarts peak tracking from the current live size.
pub fn reset_peak() {
    HEAP.reset_peak();
}

/// The result of running a child process to completion.
pub struct ChildRun {
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub status: ExitStatus,
    /// Wall time from spawn until the child was reaped.
    pub wall: Duration,
    /// Peak resident set size of exactly this child, in bytes.
    pub rss_peak: Option<u64>,
}

/// Runs a command with piped output and returns its output, wall time and the
/// peak RSS of that one process.
pub fn run_child(mut command: Command) -> io::Result<ChildRun> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = command.spawn()?;

    let mut stderr = child.stderr.take().expect("stderr is piped");
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        stderr.read_to_end(&mut buf).ok();
        String::from_utf8_lossy(&buf).into_owned()
    });
    let mut stdout = Vec::new();
    child
        .stdout
        .take()
        .expect("stdout is piped")
        .read_to_end(&mut stdout)?;
    let stderr = stderr_reader.join().unwrap_or_default();

    let (status, rss_peak) = wait(&mut child)?;
    Ok(ChildRun {
        stdout,
        stderr,
        status,
        wall: start.elapsed(),
        rss_peak,
    })
}

/// Waits for the child and returns its exit status and peak RSS.
///
/// `wait4` reports the resource usage of this child alone. `RUSAGE_CHILDREN`
/// would be a running maximum over all children reaped so far and is useless
/// when measuring several children in sequence.
#[cfg(unix)]
fn wait(child: &mut Child) -> io::Result<(ExitStatus, Option<u64>)> {
    use std::os::unix::process::ExitStatusExt;

    let pid = libc::pid_t::try_from(child.id()).expect("pid fits");
    let mut status = 0;
    // SAFETY: `rusage` is plain old data that `wait4` fills in.
    let mut rusage: libc::rusage = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: Both pointers refer to live local variables.
        let ret = unsafe { libc::wait4(pid, &mut status, 0, &mut rusage) };
        if ret >= 0 {
            break;
        }
        let err = io::Error::last_os_error();
        if err.kind() != io::ErrorKind::Interrupted {
            return Err(err);
        }
    }

    // Linux reports KiB, macOS reports bytes.
    let unit: u64 = if cfg!(target_os = "macos") { 1 } else { 1024 };
    let maxrss = u64::try_from(rusage.ru_maxrss).unwrap_or(0);
    Ok((ExitStatus::from_raw(status), Some(maxrss * unit)))
}

#[cfg(not(unix))]
fn wait(child: &mut Child) -> io::Result<(ExitStatus, Option<u64>)> {
    Ok((child.wait()?, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_survives_frees_until_reset() {
        let tracker = Tracker::new();
        tracker.grow(100);
        tracker.grow(50);
        tracker.shrink(120);
        assert_eq!(tracker.current.load(Relaxed), 30);
        assert_eq!(tracker.peak.load(Relaxed), 150);
        tracker.reset_peak();
        assert_eq!(tracker.peak.load(Relaxed), 30);
        tracker.grow(10);
        assert_eq!(tracker.peak.load(Relaxed), 40);
    }

    #[test]
    fn resize_accounts_growth_and_shrinkage() {
        let tracker = Tracker::new();
        tracker.grow(100);
        tracker.resize(100, 400);
        assert_eq!(tracker.current.load(Relaxed), 400);
        assert_eq!(tracker.peak.load(Relaxed), 400);
        tracker.resize(400, 10);
        assert_eq!(tracker.current.load(Relaxed), 10);
        assert_eq!(tracker.peak.load(Relaxed), 400);
    }

    #[test]
    fn a_child_reports_its_own_exit_and_output() {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.arg("--list").arg("--exact").arg("no-such-test");
        let run = run_child(command).unwrap();
        assert!(run.status.success());
        assert!(run.wall > Duration::ZERO);
        #[cfg(unix)]
        assert!(run.rss_peak.is_some_and(|rss| rss > 0));
    }
}
