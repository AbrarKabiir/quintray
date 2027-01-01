//! Everything that lives as long as the window: the queue, the engines and the history.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io};

use quintray_core::arrivals::keep_picture;
use quintray_core::convert::Request;
use quintray_core::engines::Engines;
use quintray_core::fit::Fit;
use quintray_core::office::to_pdf::OfficePdf;
use quintray_core::office::to_word::ToWord;
use quintray_core::pack::{Pack, fill};
use quintray_core::pages::{Arrange, Leaf, Parts, Split};
use quintray_core::pdf_pictures::PagePictures;
use quintray_core::picture_pdf::Album;
use quintray_core::process::stop_engines_with_us;
use quintray_core::queue::{JobId, Limits, Queue, Task};
use quintray_core::scan::{Scan, ScanTo};
use quintray_core::session::Session;
use quintray_core::shrink::{Photos, Shrink};
use quintray_core::study::cards::Study;
use quintray_core::study::day::now;

use crate::news::Page;
use crate::shelves::{Needs, Shelves};
use crate::wire::{JobNews, PaperWish, Wish, Work};

/// Closing the window again after this long means "yes, stop them". A double click does not.
const INSISTS: Duration = Duration::from_secs(1);

/// Lies in the folder for more languages.
const HOW_TO: &str = "Quintray can read English and Bangla. To add another language, put its file into \
this folder, such as deu.traineddata for German.\r\n\r\nThe files come from the makers of Tesseract: \
github.com/tesseract-ocr/tessdata_best\r\n\r\nThen choose \"Read\" in Quintray once more, and the \
language is there.\r\n";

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
    /// The library. The queue tells it of every job.
    pub shelves: Arc<Shelves>,
    /// The cards and the deadlines, from the first time that somebody asks for them.
    study: OnceLock<Study>,
    opening_study: Mutex<()>,
    /// When the person was asked whether the jobs may be stopped, until there is an answer.
    asked: Mutex<Option<Instant>>,
}

impl Desk {
    pub fn new(page: Page, data: PathBuf, pictures: PathBuf) -> io::Result<Self> {
        stop_engines_with_us()?;
        let session = Session::start_somehow(&data);
        let engines = Engines::find().with_scratch(session.scratch());
        let news = page.gather_jobs();
        let shelves = Arc::new(Shelves::default());
        let ear = Arc::clone(&shelves);
        let queue = Queue::new(
            engines.clone(),
            Limits::for_this_pc(),
            session.history(),
            move |job| {
                ear.job(job.id, job.state.is_final());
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
            shelves,
            study: OnceLock::new(),
            opening_study: Mutex::default(),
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

    /// Opens the index and looks for what is new. It takes a moment, so nobody should wait for it.
    pub fn open_library(&self, on_battery: bool) {
        self.shelves.open(&Needs {
            data: &self.data,
            engines: &self.engines,
            languages: self.languages(),
            page: &self.page,
            on_battery,
        });
    }

    /// When it cannot be opened, the next one who asks tries again: the drive may have room by then.
    pub fn study(&self) -> Result<&Study, String> {
        let _only_one = self.opening_study.lock();
        if let Some(study) = self.study.get() {
            return Ok(study);
        }
        let study = Study::open(&self.data, now()).map_err(|error| error.to_string())?;
        Ok(self.study.get_or_init(|| study))
    }

    pub fn stays_open(&self) {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The engines have to be gone before their folder is removed.
    pub fn end(&self) {
        self.shelves.end();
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

    /// The same for the office.
    pub fn work(&self, wishes: Vec<PaperWish>) {
        self.queue.forget_finished();
        let scratch = self.session.scratch();
        let task = |wish: PaperWish| {
            // A job without files is a mistake of the page.
            let first = wish.paths.first()?;
            let folder = wish
                .folder
                .clone()
                .unwrap_or_else(|| beside(first, scratch, &self.pictures));
            Some((wish.job, task(wish, folder, self.languages())?))
        };
        self.queue
            .add_as(wishes.into_iter().filter_map(task).collect());
    }

    /// Where a person puts more languages.
    pub fn languages(&self) -> PathBuf {
        self.data.join("languages")
    }

    /// Makes that folder and the note in it.
    pub fn explain_languages(&self) -> io::Result<PathBuf> {
        let folder = self.languages();
        fs::create_dir_all(&folder)?;
        let note = folder.join("How to add a language.txt");
        fs::write(&note, HOW_TO)?;
        Ok(note)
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

/// The folder of a file, where the new one goes too.
fn beside(path: &Path, scratch: &Path, pictures: &Path) -> PathBuf {
    match path.parent() {
        // This folder is emptied when Quintray is closed.
        _ if path.starts_with(scratch) => pictures.to_owned(),
        Some(folder) => folder.to_owned(),
        None => path.to_owned(),
    }
}

fn task(wish: PaperWish, folder: PathBuf, languages: PathBuf) -> Option<Arc<dyn Task>> {
    let mut inputs = wish.paths;
    // Most take one file. The page sends exactly one then.
    let input = inputs.first()?.clone();
    Some(match wish.work {
        Work::Join => Arc::new(Arrange {
            inputs,
            leaves: None,
            folder,
        }),
        Work::Arrange { leaves } => {
            let leaf = |leaf: crate::wire::Leaf| Leaf {
                file: 0,
                page: leaf.page as usize,
                turn: leaf.turn,
            };
            inputs.truncate(1);
            Arc::new(Arrange {
                inputs,
                leaves: Some(leaves.into_iter().map(leaf).collect()),
                folder,
            })
        }
        Work::SplitEvery { pages } => Arc::new(Split {
            input,
            parts: Parts::Every(pages.max(1) as usize),
            folder,
        }),
        Work::SplitAt { parts } => {
            let part = |[first, last]: [u32; 2]| (first as usize, last as usize);
            Arc::new(Split {
                input,
                parts: Parts::Ranges(parts.into_iter().map(part).collect()),
                folder,
            })
        }
        Work::Shrink { smallest } => Arc::new(Shrink {
            input,
            photos: if smallest {
                Photos::Small
            } else {
                Photos::Good
            },
            folder,
        }),
        Work::Pictures { to, dpi } => Arc::new(PagePictures {
            input,
            pages: None,
            to,
            // Below that, thin letters vanish, and the check rightly says so.
            dpi: dpi.clamp(72, 600),
            folder,
        }),
        Work::Album => Arc::new(Album { inputs, folder }),
        Work::ToPdf { microsoft } => Arc::new(OfficePdf {
            input,
            microsoft,
            folder,
        }),
        Work::ToWord { microsoft } => Arc::new(ToWord {
            input,
            microsoft,
            folder,
        }),
        Work::Fit {
            limit,
            clean,
            or_smallest,
        } => Arc::new(Fit {
            input,
            limit: limit.map(Into::into),
            clean,
            or_smallest,
            folder,
        }),
        Work::Pack {
            name,
            put_back,
            most,
        } => Arc::new(Pack {
            root: input,
            // The name was made by `Named::by`, but it comes from the page.
            name: fill(&name.replace(['{', '}'], ""), &|_| None).ok()?,
            put_back,
            most,
            folder,
        }),
        Work::Read {
            languages: codes,
            pdf,
        } => Arc::new(Scan {
            inputs,
            languages: codes,
            own_languages: Some(languages),
            to: if pdf { ScanTo::Pdf } else { ScanTo::Text },
            folder,
        }),
    })
}

fn request(wish: Wish, scratch: &Path, pictures: &Path) -> (JobId, Request) {
    let folder = wish.folder.clone();
    let request = Request {
        folder: folder.unwrap_or_else(|| beside(&wish.path, scratch, pictures)),
        input: wish.path,
        to: wish.to,
        smallest: wish.smallest,
    };
    (wish.job, request)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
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

    #[test]
    fn every_wish_of_the_office_becomes_its_own_work() {
        let works = [
            (Work::Join, "Arrange"),
            (Work::Arrange { leaves: vec![] }, "Arrange"),
            (Work::SplitEvery { pages: 0 }, "Split"),
            (
                Work::SplitAt {
                    parts: vec![[0, 1]],
                },
                "Split",
            ),
            (Work::Shrink { smallest: true }, "Shrink"),
            (Work::Album, "Album"),
            (Work::ToPdf { microsoft: false }, "OfficePdf"),
            (Work::ToWord { microsoft: true }, "ToWord"),
            (
                Work::Fit {
                    limit: None,
                    clean: true,
                    or_smallest: false,
                },
                "Fit",
            ),
            (
                Work::Pack {
                    name: "Lab3".into(),
                    put_back: ["bin".into()].into(),
                    most: None,
                },
                "Pack",
            ),
        ];
        for (work, name) in works {
            let wish = PaperWish {
                job: 1,
                paths: vec![r"D:\a.pdf".into()],
                work,
                folder: None,
            };
            let task = task(wish, r"D:\new".into(), PathBuf::new()).unwrap();
            let words = format!("{task:?}");
            assert!(words.starts_with(name), "{words}");
            assert!(words.contains("new"), "{words}");
            assert_eq!(task.inputs(), [PathBuf::from(r"D:\a.pdf")]);
        }
        let empty = PaperWish {
            job: 1,
            paths: vec![],
            work: Work::Join,
            folder: None,
        };
        assert!(task(empty, PathBuf::new(), PathBuf::new()).is_none());
    }
}
