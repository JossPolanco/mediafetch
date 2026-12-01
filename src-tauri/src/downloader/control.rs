use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

pub const DOWNLOAD_CANCELLED_ERR: &str = "__DOWNLOAD_CANCELLED__";

/// SIGNAL RETURNED WHEN A DOWNLOAD IS PAUSED OR CANCELLED BY THE USER.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseOrCancel {
    Paused,
    Cancelled,
}

#[derive(Default)]
pub struct DownloadControl {
    cancelled: AtomicBool,
    paused: AtomicBool,
    notify: Notify,
}

impl DownloadControl {
    pub fn reset(&self) {
        self.cancelled.store(false, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn pause(&self) {
        if !self.is_cancelled() {
            self.paused.store(true, Ordering::SeqCst);
            self.notify.notify_waiters();
        }
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    /// WAITS UNTIL THE USER CLICKS THE CANCEL BUTTON.
    pub async fn wait_for_cancel(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    /// WAITS UNTIL THE USER CLICKS EITHER THE PAUSE OR CANCEL BUTTON.
    #[allow(dead_code)]
    pub async fn wait_for_pause_or_cancel(&self) -> PauseOrCancel {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return PauseOrCancel::Cancelled;
            }
            if self.is_paused() {
                return PauseOrCancel::Paused;
            }
            notified.await;
        }
    }

    /// IF THE DOWNLOAD IS PAUSED, WAITS UNTIL IT IS RESUMED OR CANCELLED.
    pub async fn wait_if_paused_or_cancelled(&self) -> Result<(), &'static str> {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return Err(DOWNLOAD_CANCELLED_ERR);
            }
            if !self.is_paused() {
                return Ok(());
            }
            notified.await;
        }
    }

    /// SLEEPS FOR THE GIVEN TIME, BUT WAKES UP IMMEDIATELY IF THE USER CANCELS THE DOWNLOAD.
    pub async fn sleep_or_cancel(&self, duration: Duration) -> Result<(), &'static str> {
        let deadline = Instant::now() + duration;
        loop {
            if self.is_cancelled() {
                return Err(DOWNLOAD_CANCELLED_ERR);
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(());
            }
            let remaining = deadline - now;
            let notified = self.notify.notified();
            tokio::select! {
                _ = tokio::time::sleep(remaining) => return Ok(()),
                _ = notified => {
                    if self.is_cancelled() {
                        return Err(DOWNLOAD_CANCELLED_ERR);
                    }
                }
            }
        }
    }
}
