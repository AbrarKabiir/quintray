//! Carries what happens in the queue, and over the window, to the page.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use tauri::ipc::Channel;

use crate::wire::{Drag, JobNews};

/// Six jobs can tell of progress many times a second. The page draws at most this often.
const GATHER: Duration = Duration::from_millis(40);

/// The page that listens. There is none until it has loaded.
#[derive(Clone, Default)]
pub struct Page(Arc<Mutex<Option<Lines>>>);

struct Lines {
    jobs: Channel<Vec<JobNews>>,
    drags: Channel<Drag>,
    closing: Channel<()>,
}

impl Page {
    /// A page that was loaded again takes the place of the old one. Says whether there was one.
    pub fn listens(
        &self,
        jobs: Channel<Vec<JobNews>>,
        drags: Channel<Drag>,
        closing: Channel<()>,
    ) -> bool {
        let lines = Lines {
            jobs,
            drags,
            closing,
        };
        let mut place = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        place.replace(lines).is_some()
    }

    /// Says whether there is a page that can hear it.
    fn tell(&self, tell: impl Fn(&Lines) -> tauri::Result<()>) -> bool {
        let lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.as_ref().is_some_and(|lines| tell(lines).is_ok())
    }

    pub fn tell_drag(&self, drag: &Drag) {
        // Without a page there is nothing to show it on.
        let _ = self.tell(|lines| lines.drags.send(drag.clone()));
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
