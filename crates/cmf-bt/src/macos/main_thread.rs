//! IOBluetooth only works on the main thread and delivers callbacks on the main
//! run loop. These helpers let any thread run work there and wait for callbacks.

use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_foundation::{NSDate, NSRunLoop};

use crate::error::BtError;

const PUMP_SLICE: f64 = 0.05;

pub fn on_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

/// Runs `f` on the main thread and returns its result. From another thread this
/// blocks until the main run loop services the main queue, so the host app must
/// be running it (Tauri does).
pub fn run_on_main<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    if on_main_thread() {
        return f();
    }
    let mut out = None;
    DispatchQueue::main().exec_sync(|| out = Some(f()));
    out.expect("main queue ran the closure")
}

/// Waits for a callback result. On the main thread the run loop is pumped so the
/// callback can fire at all; elsewhere this is a plain blocking receive.
pub fn wait<T>(rx: &Receiver<T>, timeout: Duration, what: &'static str) -> Result<T, BtError> {
    if !on_main_thread() {
        return rx.recv_timeout(timeout).map_err(|e| match e {
            RecvTimeoutError::Timeout => BtError::Timeout(what),
            RecvTimeoutError::Disconnected => BtError::Closed,
        });
    }
    let deadline = Instant::now() + timeout;
    loop {
        match rx.try_recv() {
            Ok(v) => return Ok(v),
            Err(TryRecvError::Disconnected) => return Err(BtError::Closed),
            Err(TryRecvError::Empty) => {}
        }
        if Instant::now() > deadline {
            return Err(BtError::Timeout(what));
        }
        pump(PUMP_SLICE);
    }
}

/// Runs the current thread's run loop for `secs`.
pub fn pump(secs: f64) {
    let until = NSDate::dateWithTimeIntervalSinceNow(secs);
    NSRunLoop::currentRunLoop().runUntilDate(&until);
}
