//! Writes the few parts of a PDF that Quintray's own pages need. Each part goes to the drive at
//! once, so a hundred photos never have to be in memory together.

use std::io::{self, Write};

/// The number of an object. Others point to it with "7 0 R".
pub(crate) type Ref = usize;

const CATALOG: Ref = 1;
const PAGES: Ref = 2;

pub(crate) struct Writer<W: Write> {
    out: W,
    written: u64,
    /// Where each object starts. The first two are known only at the end.
    places: Vec<u64>,
    pages: Vec<Ref>,
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> io::Result<Self> {
        let mut writer = Writer {
            out,
            written: 0,
            places: vec![0; PAGES],
            pages: Vec::new(),
        };
        // The four strange letters tell other programs that this file is not text.
        writer.write(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")?;
        Ok(writer)
    }

    pub fn object(&mut self, text: &str) -> io::Result<Ref> {
        self.add(&[text.as_bytes()])
    }

    pub fn stream(&mut self, about: &str, data: &[u8]) -> io::Result<Ref> {
        let head = format!("<< {about} /Length {} >>\nstream\n", data.len());
        self.add(&[head.as_bytes(), data, b"\nendstream"])
    }

    /// Adds a page of this size in points. `content` says what to draw, and `resources` with what.
    pub fn page(&mut self, size: (f32, f32), content: Ref, resources: &str) -> io::Result<()> {
        let (width, height) = size;
        let page = self.object(&format!(
            "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {width} {height}] \
             /Contents {content} 0 R /Resources << {resources} >> >>"
        ))?;
        self.pages.push(page);
        Ok(())
    }

    /// Writes the list of pages, and at the very end the list of where everything is.
    pub fn finish(mut self) -> io::Result<()> {
        let kids: Vec<_> = self
            .pages
            .iter()
            .map(|page| format!("{page} 0 R"))
            .collect();
        let (count, kids) = (kids.len(), kids.join(" "));
        let pages = format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>");
        self.put(PAGES, &[pages.as_bytes()])?;
        let catalog = format!("<< /Type /Catalog /Pages {PAGES} 0 R >>");
        self.put(CATALOG, &[catalog.as_bytes()])?;
        let start = self.written;
        let size = self.places.len() + 1;
        let mut list = format!("xref\n0 {size}\n0000000000 65535 f \n");
        for place in &self.places {
            list += &format!("{place:010} 00000 n \n");
        }
        list += &format!(
            "trailer\n<< /Size {size} /Root {CATALOG} 0 R >>\nstartxref\n{start}\n%%EOF\n"
        );
        self.write(list.as_bytes())?;
        self.out.flush()
    }

    /// Writes an object under a new number.
    fn add(&mut self, parts: &[&[u8]]) -> io::Result<Ref> {
        self.places.push(0);
        let number = self.places.len();
        self.put(number, parts)?;
        Ok(number)
    }

    fn put(&mut self, number: Ref, parts: &[&[u8]]) -> io::Result<()> {
        self.places[number - 1] = self.written;
        self.write(format!("{number} 0 obj\n").as_bytes())?;
        for part in parts {
            self.write(part)?;
        }
        self.write(b"\nendobj\n")
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.written += bytes.len() as u64;
        self.out.write_all(bytes)
    }
}
