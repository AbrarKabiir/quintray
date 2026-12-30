//! Everything that lives as long as the window: the queue, the engines and the history.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use quintray_core::arrivals::keep_picture;
use quintray_core::convert::Request;
use quintray_core::engines::Engines;
use quintray_core::process::stop_engines_with_us;
use quintray_core::queue::{JobId, Limits, Queue};
use quintray_core::session::Session;

use crate::news::Page;
use crate::wire::{JobNews, Wish};

/// Closing the window again after this long means "yes, stop them". A double click does not.
const INSISTS: Duration = Duration::from_secs(1);

pub struct Desk {
    pub queue: Queue,
    pub engines: Engines,
    pub session: Session,
    pub data: PathBuf,
    /// Where a converted picture goes that was pasted and has no original to lie next to.
    pictures: PathBuf,
    pub page: Page,
    /// Held while a dialog of Windows is open. A double click must not open two.
    pub dialog: Mutex<()>,
    /// When the person was asked whether the jobs may be stopped, until there is an answer.
    asked: Mutex<Option<Instant>>,
}

impl Desk {
    pub fn new(page: Page, data: PathBuf, pictures: PathBuf) -> io::Result<Self> {
        stop_engines_with_us()?;
        let session = Session::start_somehow(&data);
        let engines = Engines::find().with_scratch(session.scratch());
        let news = page.gather_jobs();
        let queue = Queue::new(
            engines.clone(),
            Limits::for_this_pc(),
            session.history(),
            move |job| {
                let state = (&job.state).into();
                // Nobody listens any more when the program ends.
                let _ = news.send(JobNews { job: job.id, state });
            },
        );
        Ok(Desk {
            queue,
            engines,
            session,
            data,
            pictures,
            page,
            dialog: Mutex::default(),
            asked: Mutex::default(),
        })
    }

    /// While files are converted, the page asks first. It may not answer any more, so whoever
    /// closes the window a second time gets their way.
    pub fn may_close(&self) -> bool {
        if !self.queue.is_busy() {
            return true;
        }
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let at = *asked.get_or_insert_with(Instant::now);
        at.elapsed() > INSISTS || !self.page.tell_closing()
    }

    pub fn stays_open(&self) {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The engines have to be gone before their folder is removed.
    pub fn end(&self) {
        self.queue.stop();
        self.session.end();
    }

    pub fn convert(&self, wishes: Vec<Wish>) {
        // The page keeps its own list of what has ended.
        self.queue.forget_finished();
        let scratch = self.session.scratch();
        let request = |wish| request(wish, scratch, &self.pictures);
        self.queue.add_as(wishes.into_iter().map(request).collect());
    }

    /// Copied files, or a copied picture that is saved as a file first.
    pub fn paste(&self) -> Vec<PathBuf> {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return Vec::new();
        };
        if let Ok(files) = clipboard.get().file_list()
            && !files.is_empty()
        {
            return files;
        }
        let Ok(picture) = clipboard.get_image() else {
            return Vec::new();
        };
        let size = (picture.width.try_into(), picture.height.try_into());
        let (Ok(width), Ok(height)) = size else {
            return Vec::new();
        };
        let kept = keep_picture(self.session.scratch(), width, height, &picture.bytes);
        kept.into_iter().collect()
    }
}

fn request(wish: Wish, scratch: &Path, pictures: &Path) -> (JobId, Request) {
    let beside = || match wish.path.parent() {
        // This folder is emptied when Quintray is closed.
        _ if wish.path.starts_with(scratch) => pictures.to_owned(),
        Some(folder) => folder.to_owned(),
        None => wish.path.clone(),
    };
    let request = Request {
        folder: wish.folder.clone().unwrap_or_else(beside),
        input: wish.path,
        to: wish.to,
        smallest: wish.smallest,
    };
    (wish.job, request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use quintray_core::formats::Format;

    #[test]
    fn a_new_file_lies_next_to_its_original_unless_there_is_a_better_place() {
        let (scratch, pictures) = (Path::new(r"C:\data\sessions\7"), Path::new(r"C:\Pictures"));
        let folder_of = |path: &str, folder: Option<&str>| {
            let wish = Wish {
                job: 5,
                path: path.into(),
                to: Format::Jpg,
                smallest: false,
                folder: folder.map(PathBuf::from),
            };
            let (job, request) = request(wish, scratch, pictures);
            assert_eq!((job, request.input.as_path()), (5, Path::new(path)));
            request.folder
        };
        let pasted = r"C:\data\sessions\7\pasted-1\Pasted picture.png";
        assert_eq!(folder_of(r"D:\trip\a.png", None), Path::new(r"D:\trip"));
        assert_eq!(
            folder_of(r"D:\trip\a.png", Some(r"E:\new")),
            Path::new(r"E:\new")
        );
        assert_eq!(folder_of(pasted, None), pictures);
        assert_eq!(folder_of(pasted, Some(r"E:\new")), Path::new(r"E:\new"));
    }
}
