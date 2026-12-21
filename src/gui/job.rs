//! Runs long operations outside the window's thread, with progress and a stop button.
use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

type Step<'a> = &'a (dyn Fn(u64, u64) + Sync);

pub struct Job<T> {
    title: &'static str,
    can_stop: bool,
    cancelled: Arc<AtomicBool>,
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    result: Receiver<T>,
}

impl<T: Send + 'static> Job<T> {
    pub fn start(
        ctx: &egui::Context,
        title: &'static str,
        can_stop: bool,
        work: impl FnOnce(&AtomicBool, Step) -> T + Send + 'static,
    ) -> Self {
        let (sender, result) = channel();
        let (cancelled, done, total): (Arc<AtomicBool>, Arc<AtomicU64>, Arc<AtomicU64>) = Default::default();
        let (ctx, stop, at, of) = (ctx.clone(), cancelled.clone(), done.clone(), total.clone());
        thread::spawn(move || {
            let step = |now: u64, all: u64| {
                at.store(now, Ordering::Relaxed);
                of.store(all, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let value = work(&stop, &step);
            // when the window is closed nobody is waiting for the result
            let _ = sender.send(value);
            ctx.request_repaint();
        });
        Self { title, can_stop, cancelled, done, total, result }
    }

    /// `Some(Err)` when the operation crashed.
    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.result.try_recv() {
            Ok(value) => Some(Ok(value)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The operation stopped unexpectedly".into())),
        }
    }

    pub fn show(&self, ui: &mut egui::Ui) {
        let (done, total) = (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed));
        ui.label(self.title);
        if total > 0 {
            ui.add(egui::ProgressBar::new((done as f64 / total as f64) as f32).desired_height(8.0));
        } else {
            ui.spinner();
        }
        if !self.can_stop {
            return;
        }
        let stopping = self.cancelled.load(Ordering::Relaxed);
        if ui.add_enabled(!stopping, egui::Button::new(if stopping { "Stopping…" } else { "Stop" })).clicked()
        {
            self.stop();
        }
    }

    pub fn stop(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
