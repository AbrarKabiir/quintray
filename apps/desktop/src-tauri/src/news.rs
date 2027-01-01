//! Carries what happens in the queue, and over the window, to the page.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::ipc::Channel;

use crate::wire::{Drag, JobNews};
use crate::wire_find::IndexNews;

/// Six jobs can tell of progress many times a second. The page draws at most this often.
const GATHER: Duration = Duration::from_millis(40);

/// The page that listens. There is none until it has loaded.
#[derive(Clone, Default)]
pub struct Page {
    lines: Arc<Mutex<Option<Lines>>>,
    index: Arc<Mutex<Index>>,
}

struct Lines {
    jobs: Channel<Vec<JobNews>>,
    drags: Channel<Drag>,
    closing: Channel<()>,
    index: Channel<IndexNews>,
}

/// What the index does. Many small files are read in a second, and nobody can read their names then.
#[derive(Default)]
struct Index {
    last: Option<IndexNews>,
    told: Option<Instant>,
}

/// The names of files change at most this often.
const READABLE: Duration = Duration::from_millis(100);

impl Page {
    /// A page that was loaded again takes the place of the old one. Says whether there was one.
    pub fn listens(
        &self,
        jobs: Channel<Vec<JobNews>>,
        drags: Channel<Drag>,
        closing: Channel<()>,
        index: Channel<IndexNews>,
    ) -> bool {
        let lines = Lines {
            jobs,
            drags,
            closing,
            index,
        };
        // It may have begun to read before the page could hear of it.
        if let Some(last) = &lock(&self.index).last {
            let _ = lines.index.send(last.clone());
        }
        let mut place = lock(&self.lines);
        place.replace(lines).is_some()
    }

    /// Says whether there is a page that can hear it.
    fn tell(&self, tell: impl Fn(&Lines) -> tauri::Result<()>) -> bool {
        let lines = lock(&self.lines);
        lines.as_ref().is_some_and(|lines| tell(lines).is_ok())
    }

    pub fn tell_drag(&self, drag: &Drag) {
        // Without a page there is nothing to show it on.
        let _ = self.tell(|lines| lines.drags.send(drag.clone()));
    }

    /// Every state is told, and of the files while it works only some.
    pub fn tell_index(&self, news: IndexNews) {
        let mut index = lock(&self.index);
        let is_work = matches!(news, IndexNews::Working { .. });
        let is_soon = index.told.is_some_and(|told| told.elapsed() < READABLE);
        index.last = Some(news.clone());
        if is_work && is_soon {
            return;
        }
        index.told = Some(Instant::now());
        let _ = self.tell(|lines| lines.index.send(news.clone()));
    }

    /// The person wants to close the window while files are converted.
    pub fn tell_closing(&self) -> bool {
        self.tell(|lines| lines.closing.send(()))
    }

    /// Whoever gets the sender may use it from any thread and never has to wait.
    pub fn gather_jobs(&self) -> Sender<JobNews> {
        let (sender, news) = channel();
        let page = self.clone();
        thread::spawn(move || {
            while let Some(batch) = next_batch(&news) {
                let _ = page.tell(|lines| lines.jobs.send(batch.clone()));
            }
        });
        sender
    }
}

fn lock<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits for news, and then a little longer for more. `None` when no more can come.
fn next_batch(news: &Receiver<JobNews>) -> Option<Vec<JobNews>> {
    let first = news.recv().ok()?;
    thread::sleep(GATHER);
    Some(newest([first].into_iter().chain(news.try_iter())))
}

/// Only the last state of each job counts.
fn newest(news: impl Iterator<Item = JobNews>) -> Vec<JobNews> {
    let mut places = HashMap::new();
    let mut kept: Vec<JobNews> = Vec::new();
    for one in news {
        let place = *places.entry(one.job).or_insert(kept.len());
        match kept.get_mut(place) {
            Some(old) => *old = one,
            None => kept.push(one),
        }
    }
    kept
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::wire::JobState::{Checking, Queued, Running};

    #[test]
    fn a_batch_has_the_last_word_about_each_job() {
        let (sender, news) = channel();
        let say = |job, state| sender.send(JobNews { job, state }).unwrap();
        say(1, Queued);
        say(2, Queued);
        say(1, Running { share: 0.1 });
        say(1, Running { share: 0.2 });
        say(2, Checking);
        let batch = next_batch(&news).unwrap();
        let hoped = [(1, Running { share: 0.2 }), (2, Checking)];
        assert_eq!(batch, hoped.map(|(job, state)| JobNews { job, state }));

        say(3, Queued);
        drop(sender);
        assert_eq!(next_batch(&news).unwrap().len(), 1);
        assert_eq!(next_batch(&news), None);
    }
}
