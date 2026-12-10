use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tao::event_loop::EventLoopProxy;

use crate::ipc::UserEvent;
use crate::power;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerStatus {
    Standby,
    Armed,
    Paused,
    Triggered,
}

#[derive(Debug)]
struct InnerState {
    status: TimerStatus,
    deadline: Option<Instant>,
    last_reported_rem: u64,
    paused_remaining: u64,
    warned_ten_sec: bool,
}

/// Authoritative, drift-free wall-clock countdown engine backed by `Instant`.
/// Continues ticking reliably even when the UI window is minimized/hidden to tray.
#[derive(Clone)]
pub struct TimerController {
    inner: Arc<Mutex<InnerState>>,
    dry_run: bool,
}

impl TimerController {
    pub fn new(proxy: EventLoopProxy<UserEvent>, dry_run: bool) -> Self {
        let inner = Arc::new(Mutex::new(InnerState {
            status: TimerStatus::Standby,
            deadline: None,
            last_reported_rem: 1800,
            paused_remaining: 1800,
            warned_ten_sec: false,
        }));

        let thread_state = Arc::clone(&inner);
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(180));

                let mut guard = match thread_state.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };

                if guard.status != TimerStatus::Armed {
                    continue;
                }

                let Some(deadline) = guard.deadline else {
                    continue;
                };

                let now = Instant::now();
                if now >= deadline {
                    guard.status = TimerStatus::Triggered;
                    guard.deadline = None;
                    guard.last_reported_rem = 0;
                    drop(guard);

                    let _ = power::trigger_shutdown(dry_run);
                    let _ = proxy.send_event(UserEvent::ShutdownTriggered);
                    continue;
                }

                let rem_secs = deadline.saturating_duration_since(now).as_secs_f64().ceil() as u64;
                if rem_secs != guard.last_reported_rem {
                    guard.last_reported_rem = rem_secs;
                    if rem_secs <= 10 && !guard.warned_ten_sec {
                        guard.warned_ten_sec = true;
                        let _ = proxy.send_event(UserEvent::RestoreForWarning(rem_secs));
                    } else {
                        let _ = proxy.send_event(UserEvent::TickRemaining(rem_secs));
                    }
                }
            }
        });

        Self { inner, dry_run }
    }

    pub fn arm(&self, seconds: u64) {
        let clamped = seconds.max(1);
        power::reset_dispatch_guard();
        if let Ok(mut guard) = self.inner.lock() {
            guard.status = TimerStatus::Armed;
            guard.deadline = Some(Instant::now() + Duration::from_secs(clamped));
            guard.last_reported_rem = clamped;
            guard.paused_remaining = clamped;
            guard.warned_ten_sec = clamped <= 10;
        }
    }

    pub fn pause(&self, remaining: u64) {
        if let Ok(mut guard) = self.inner.lock() {
            let rem = if let Some(dl) = guard.deadline {
                dl.saturating_duration_since(Instant::now()).as_secs().max(1)
            } else {
                remaining.max(1)
            };
            guard.status = TimerStatus::Paused;
            guard.deadline = None;
            guard.paused_remaining = rem;
            guard.last_reported_rem = rem;
        }
    }

    pub fn abort(&self) {
        power::reset_dispatch_guard();
        if let Ok(mut guard) = self.inner.lock() {
            guard.status = TimerStatus::Standby;
            guard.deadline = None;
            guard.warned_ten_sec = false;
        }
    }

    pub fn add_seconds(&self, delta: u64) -> Option<u64> {
        let mut guard = self.inner.lock().ok()?;
        match guard.status {
            TimerStatus::Armed => {
                let current_rem = guard
                    .deadline
                    .map(|dl| dl.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64)
                    .unwrap_or(guard.last_reported_rem);
                let next = current_rem.saturating_add(delta);
                guard.deadline = Some(Instant::now() + Duration::from_secs(next));
                guard.last_reported_rem = next;
                guard.warned_ten_sec = next <= 10;
                Some(next)
            }
            TimerStatus::Paused => {
                let next = guard.paused_remaining.saturating_add(delta);
                guard.paused_remaining = next;
                guard.last_reported_rem = next;
                Some(next)
            }
            _ => None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.inner
            .lock()
            .map(|g| matches!(g.status, TimerStatus::Armed))
            .unwrap_or(false)
    }

    pub fn trigger_now(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.status = TimerStatus::Triggered;
            guard.deadline = None;
        }
        let _ = power::trigger_shutdown(self.dry_run);
    }
}
