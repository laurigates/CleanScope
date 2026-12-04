//! Reconnection primitives shared by the camera loop and the Android attach callback.
//!
//! These are platform-independent so they can be unit-tested on desktop. The Android
//! wiring (JNI callback, camera loop) lives in `usb.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Interval at which a waiting thread re-checks the stop flag.
const STOP_POLL: Duration = Duration::from_millis(100);

/// Why [`DeviceSignal::wait`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    /// A device attach was signalled (possibly before the wait started).
    Attached,
    /// The full timeout elapsed without a signal.
    TimedOut,
    /// The stop flag was set.
    Stopped,
}

/// One-shot "a USB device was attached" signal.
///
/// A notification that arrives while nobody is waiting stays pending until the next
/// [`wait`](Self::wait) consumes it or [`clear`](Self::clear) discards it, so an attach
/// that lands between "stream failed" and "start waiting" is not lost.
pub struct DeviceSignal {
    pending: Mutex<bool>,
    cv: Condvar,
}

impl Default for DeviceSignal {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceSignal {
    /// Create a signal with nothing pending. `const` so it can back a `static`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    /// Record an attach and wake any waiter.
    pub fn notify(&self) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *pending = true;
        self.cv.notify_all();
    }

    /// Discard a pending attach (e.g. before a stream starts on a fresh fd).
    pub fn clear(&self) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *pending = false;
    }

    /// Wait up to `timeout` for an attach, returning early if `stop` is set.
    ///
    /// Consumes the pending attach when it returns [`WaitOutcome::Attached`].
    pub fn wait(&self, timeout: Duration, stop: &AtomicBool) -> WaitOutcome {
        let deadline = Instant::now() + timeout;
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if *pending {
                *pending = false;
                return WaitOutcome::Attached;
            }
            if stop.load(Ordering::Relaxed) {
                return WaitOutcome::Stopped;
            }
            let now = Instant::now();
            if now >= deadline {
                return WaitOutcome::TimedOut;
            }
            let slice = (deadline - now).min(STOP_POLL);
            pending = self
                .cv
                .wait_timeout(pending, slice)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }
}

/// Exponential backoff between reconnection attempts.
#[derive(Debug, Clone)]
pub struct Backoff {
    initial: Duration,
    max: Duration,
    multiplier: f64,
    current: Duration,
}

impl Backoff {
    /// Create a backoff starting at `initial`, growing by `multiplier`, capped at `max`.
    #[must_use]
    pub fn new(initial: Duration, max: Duration, multiplier: f64) -> Self {
        Self {
            initial,
            max,
            multiplier,
            current: initial,
        }
    }

    /// The delay to use now; advances the internal state for the next call.
    pub fn next_delay(&mut self) -> Duration {
        let delay = self.current;
        self.current = self.current.mul_f64(self.multiplier).min(self.max);
        delay
    }

    /// Return to the initial delay (after a successful reconnect).
    pub fn reset(&mut self) {
        self.current = self.initial;
    }
}

/// What the Android attach callback should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachAction {
    /// A camera loop is running (streaming or in backoff): wake it to retry now.
    WakeReconnect,
    /// No camera loop is running: start one with a fresh file descriptor.
    StartLoop,
    /// The app has not finished setup yet; the startup path will pick the device up.
    Ignore,
}

/// Decide how to react to a USB attach.
#[must_use]
pub fn attach_action(loop_running: bool, context_ready: bool) -> AttachAction {
    match (loop_running, context_ready) {
        (true, _) => AttachAction::WakeReconnect,
        (false, true) => AttachAction::StartLoop,
        (false, false) => AttachAction::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn wait_times_out_without_signal() {
        let signal = DeviceSignal::new();
        let stop = AtomicBool::new(false);
        let start = Instant::now();
        let outcome = signal.wait(Duration::from_millis(50), &stop);
        assert_eq!(outcome, WaitOutcome::TimedOut);
        assert!(start.elapsed() >= Duration::from_millis(50));
    }

    #[test]
    fn notify_before_wait_is_not_lost() {
        let signal = DeviceSignal::new();
        let stop = AtomicBool::new(false);
        signal.notify();
        assert_eq!(
            signal.wait(Duration::from_secs(5), &stop),
            WaitOutcome::Attached
        );
    }

    #[test]
    fn wait_consumes_the_pending_signal() {
        let signal = DeviceSignal::new();
        let stop = AtomicBool::new(false);
        signal.notify();
        assert_eq!(
            signal.wait(Duration::from_millis(10), &stop),
            WaitOutcome::Attached
        );
        assert_eq!(
            signal.wait(Duration::from_millis(10), &stop),
            WaitOutcome::TimedOut
        );
    }

    #[test]
    fn clear_discards_pending_signal() {
        let signal = DeviceSignal::new();
        let stop = AtomicBool::new(false);
        signal.notify();
        signal.clear();
        assert_eq!(
            signal.wait(Duration::from_millis(10), &stop),
            WaitOutcome::TimedOut
        );
    }

    #[test]
    fn notify_from_other_thread_wakes_waiter_early() {
        let signal = Arc::new(DeviceSignal::new());
        let stop = AtomicBool::new(false);
        let notifier = Arc::clone(&signal);
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            notifier.notify();
        });
        let start = Instant::now();
        let outcome = signal.wait(Duration::from_secs(10), &stop);
        handle.join().expect("notifier thread");
        assert_eq!(outcome, WaitOutcome::Attached);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn stop_flag_ends_wait_early() {
        let signal = Arc::new(DeviceSignal::new());
        let stop = Arc::new(AtomicBool::new(false));
        let stopper = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            stopper.store(true, Ordering::Relaxed);
        });
        let start = Instant::now();
        let outcome = signal.wait(Duration::from_secs(10), &stop);
        handle.join().expect("stopper thread");
        assert_eq!(outcome, WaitOutcome::Stopped);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn pending_attach_wins_over_stop() {
        let signal = DeviceSignal::new();
        let stop = AtomicBool::new(true);
        signal.notify();
        assert_eq!(
            signal.wait(Duration::from_millis(10), &stop),
            WaitOutcome::Attached
        );
    }

    #[test]
    fn backoff_grows_and_caps() {
        let mut backoff = Backoff::new(Duration::from_secs(1), Duration::from_secs(3), 1.5);
        assert_eq!(backoff.next_delay(), Duration::from_millis(1000));
        assert_eq!(backoff.next_delay(), Duration::from_millis(1500));
        assert_eq!(backoff.next_delay(), Duration::from_millis(2250));
        assert_eq!(backoff.next_delay(), Duration::from_secs(3));
        assert_eq!(backoff.next_delay(), Duration::from_secs(3));
    }

    #[test]
    fn backoff_reset_returns_to_initial() {
        let mut backoff = Backoff::new(Duration::from_secs(1), Duration::from_secs(30), 2.0);
        backoff.next_delay();
        backoff.next_delay();
        backoff.reset();
        assert_eq!(backoff.next_delay(), Duration::from_secs(1));
    }

    #[test]
    fn attach_wakes_running_loop() {
        assert_eq!(attach_action(true, true), AttachAction::WakeReconnect);
        assert_eq!(attach_action(true, false), AttachAction::WakeReconnect);
    }

    #[test]
    fn attach_starts_loop_when_idle() {
        assert_eq!(attach_action(false, true), AttachAction::StartLoop);
    }

    #[test]
    fn attach_before_setup_is_ignored() {
        assert_eq!(attach_action(false, false), AttachAction::Ignore);
    }
}
