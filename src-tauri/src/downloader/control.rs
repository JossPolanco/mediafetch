use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

pub const DOWNLOAD_CANCELLED_ERR: &str = "__DOWNLOAD_CANCELLED__";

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

    /// Espera de forma reactiva hasta que se solicite cancelación.
    pub async fn wait_for_cancel(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }

    /// Si está en pausa, suspende el flujo hasta que se reanude o cancele.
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

    /// Duerme el tiempo indicado pero despierta al instante si se cancela la descarga.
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
