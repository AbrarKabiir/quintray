//! A job that puts three files into a new folder and then never ends.

use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;
use std::{fs, slice};

use quintray_core::convert::{Done, Problem, Stage};
use quintray_core::engines::Engines;
use quintray_core::output::Output;
use quintray_core::process::Cancel;
use quintray_core::queue::{Lane, Task};

#[derive(Debug)]
pub struct Fill {
    pub folder: PathBuf,
}

impl Task for Fill {
    fn inputs(&self) -> &[PathBuf] {
        slice::from_ref(&self.folder)
    }

    fn lane(&self) -> Lane {
        Lane::Small
    }

    fn run(
        &self,
        _: &Engines,
        _: &Cancel,
        on_stage: &mut dyn FnMut(Stage),
    ) -> Result<Done, Problem> {
        let output = Output::announced_folder(&self.folder, "Pages", &mut |partial| {
            on_stage(Stage::Naming(partial.to_owned()));
        })?;
        for number in 1..=3 {
            fs::write(output.partial().join(format!("{number}.pdf")), "half")?;
        }
        println!("filled");
        loop {
            sleep(Duration::from_secs(1));
        }
    }
}
