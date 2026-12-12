//! One outstanding request, one result, one acknowledgement. Only the tree
//! actor issues tickets and binds completions. The loader never borrows a tree.
use super::*;
use crate::{
    raster_assets::{Loader, Pictures, Request, Settings, Source},
    tree::Ticket,
};
use std::thread::JoinHandle;

pub(super) struct Setup {
    // None refreshes the pinned directories, never reopens a path by name.
    loader: Option<Loader>,
    reply: Sender<Result<(), String>>,
}
impl Owner {
    // Called on the bounded setup thread only. Serializing through the actor's
    // acknowledgement keeps the settings in sync even for concurrent callers.
    pub(super) fn configure_assets(&self, opts: Settings) -> Result<(), String> {
        let mut current = self
            .configured_assets
            .try_lock()
            .map_err(|_| "asset setup busy")?;
        let loader = if current.as_ref() == Some(&opts) {
            None
        } else {
            self.admission.require_vacant()?;
            Some(Loader::new(opts.clone())?)
        };
        let (reply, result) = bounded(1);
        self.loader
            .0
            .try_send(Setup { loader, reply })
            .map_err(|_| "asset setup unavailable")?;
        // Stop also drains the slot after joining the actor. Cover enqueue
        // after that drain, so no setup thread can wait on its own sender.
        if self.lifecycle.stop.load(Ordering::Acquire) {
            let _ = self.loader.1.try_recv();
        }
        self.actor.notify();
        result.recv().map_err(|_| "renderer is stopping")??;
        *current = Some(opts);
        Ok(())
    }
}
impl Setup {
    pub(super) fn apply(self, owner: &Owner, compute: &mut tree_actor::Compute) {
        let result = if owner.lifecycle.stop.load(Ordering::Acquire) {
            Err("renderer is stopping".into())
        } else if let Some(mut loader) = self.loader {
            // Linearize with first acceptance, not first display or even
            // consumption of the first publication by this actor.
            owner.admission.require_vacant().map(|()| {
                owner.stats.assets(&mut loader);
                compute.assets = Some(Assets::new(loader));
            })
        } else if let Some(assets) = &mut compute.assets {
            compute.request |= assets.refresh(&mut compute.tree);
            Ok(())
        } else {
            Err("asset loader unavailable".into())
        };
        let _ = self.reply.try_send(result);
    }
}

pub(super) struct Assets {
    pictures: Pictures,
    loader: Option<Loader>,
    worker: Option<Worker>,
    inflight: Option<InFlight>,
    refresh: bool,
}
#[derive(Clone, Copy)]
enum InFlight {
    Pending,
    FitsCancelled,
}
impl Assets {
    pub fn new(loader: Loader) -> Self {
        Self {
            pictures: loader.pictures.clone(),
            loader: Some(loader),
            worker: None,
            inflight: None,
            refresh: false,
        }
    }
    fn refresh(&mut self, tree: &mut Tree) -> bool {
        self.refresh = self.worker.is_some();
        let cancelled = tree.refresh_images();
        if cancelled && self.inflight.is_some() {
            self.inflight = Some(InFlight::FitsCancelled);
        }
        cancelled
    }
    /// Return whether an accepted completion may change layout/paint.
    pub fn drive(&mut self, tree: &mut Tree, wake: &Signal) -> Result<bool, String> {
        let mut changed = false;
        if let Some(state) = self.inflight
            && let Some(w) = &self.worker
        {
            match w.results.try_recv() {
                Ok((job, source)) => {
                    // Refresh already superseded file-open tickets. A fit of
                    // the old record must not be adopted by a newer draft.
                    changed = !matches!((state, &job), (InFlight::FitsCancelled, Ticket::Fit(_)))
                        && tree.complete_image(&job, source);
                    w.ack
                        .try_send(changed)
                        .map_err(|_| "image service stopped")?;
                    self.inflight = None;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => (),
                Err(_) => return Err("image service stopped".into()),
            }
        }
        if !self.refresh {
            changed |= tree.bind_ready_pictures(&self.pictures);
        }
        if self.inflight.is_none()
            && let Some(job) = tree.next_image()
        {
            if let Some(mut loader) = self.loader.take() {
                self.worker = Worker::start(wake.clone(), move |req, refresh, publish| {
                    if refresh {
                        loader.forget_names();
                    }
                    loader.fulfill(req, publish);
                })
                .ok();
            }
            if let Some(w) = &self.worker {
                // After the outstanding open has replied, it cannot repopulate
                // SVG aliases. Reset raster lookups on the same worker, ordered
                // after the last fit acknowledgement and before the next load.
                let refresh = std::mem::take(&mut self.refresh);
                if refresh {
                    self.pictures.forget_names();
                }
                w.jobs
                    .try_send((job, refresh))
                    .map_err(|_| "image service unavailable")?;
                self.inflight = Some(InFlight::Pending);
            } else {
                changed |= tree.complete_image(&job.0, Source::Failed);
                wake.notify();
            }
        }
        Ok(changed)
    }
}
impl Drop for Assets {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop();
        }
    }
}
struct Worker {
    jobs: Sender<((Ticket, Request), bool)>,
    results: Receiver<(Ticket, Source)>,
    ack: Sender<bool>,
    thread: JoinHandle<()>,
}
impl Worker {
    fn start(
        wake: Signal,
        mut load: impl FnMut(Request, bool, &mut dyn FnMut(Source) -> bool) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (jobs, rx) = bounded(1);
        let (tx, results) = bounded(1);
        let (ack, acknowledged) = bounded(1);
        let thread = std::thread::Builder::new()
            .name("emerge-image".into())
            .spawn(move || {
                while let Ok(((ticket, request), refresh)) = rx.recv() {
                    let mut ticket = Some(ticket);
                    load(request, refresh, &mut |source| {
                        let Some(ticket) = ticket.take() else {
                            return false;
                        };
                        if tx.try_send((ticket, source)).is_err() {
                            return false;
                        }
                        wake.notify();
                        acknowledged.recv().unwrap_or(false)
                    });
                }
            })?;
        Ok(Self {
            jobs,
            results,
            ack,
            thread,
        })
    }
    fn stop(self) {
        drop((self.jobs, self.results, self.ack));
        let _ = self.thread.join();
    }
}
#[cfg(test)]
mod tests;
