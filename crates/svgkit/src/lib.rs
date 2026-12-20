//! An SVG composer and parser.
//!
//! ## Example: Composing
//!
//! ```
//! use svgkit::Document;
//! use svgkit::node::element::Path;
//! use svgkit::node::element::path::Data;
//!
//! # fn main() {
//! let data = Data::new()
//!     .move_to((10, 10))
//!     .line_by((0, 50))
//!     .line_by((50, 0))
//!     .line_by((0, -50))
//!     .close();
//!
//! let path = Path::new()
//!     .set("fill", "none")
//!     .set("stroke", "black")
//!     .set("stroke-width", 3)
//!     .set("d", data);
//!
//! let document = Document::new()
//!     .set("viewBox", (0, 0, 70, 70))
//!     .add(path);
//!
//! let mut output = Vec::new();
//! svgkit::write(&mut output, &document).unwrap();
//! # }
//! ```
//!
//! ## Example: Parsing
//!
//! ```
//! use svgkit::node::element::path::{Command, Data};
//! use svgkit::node::element::tag::Path;
//! use svgkit::parser::Event;
//!
//! # fn main() {
//! let path = "image.svg";
//! # let path = "tests/fixtures/benton.svg";
//! let mut content = String::new();
//! for event in svgkit::open(path, &mut content).unwrap() {
//!     match event {
//!         Event::Tag(Path, _, attributes) => {
//!             let data = attributes.get("d").unwrap();
//!             let data = Data::parse(data).unwrap();
//!             for command in data.iter() {
//!                 match command {
//!                     &Command::Move(..) => { /* … */ },
//!                     &Command::Line(..) => { /* … */ },
//!                     _ => {}
//!                 }
//!             }
//!         }
//!         _ => {}
//!     }
//! }
//! # }
//! ```

use std::fs::File;
use std::io::{Read, Result, Write};
use std::path::Path;

pub mod node;
pub mod parser;
mod parser_support;

pub use crate::node::Node;
pub use crate::parser::Parser;

/// A document.
pub type Document = node::element::SVG;

/// Open a document.
pub fn open<T>(path: T, content: &'_ mut String) -> Result<Parser<'_>>
where
    T: AsRef<Path>,
{
    let mut file = File::open(path)?;
    file.read_to_string(content)?;
    read(content)
}

/// Read a document.
pub fn read(content: &'_ str) -> Result<Parser<'_>> {
    Ok(Parser::new(content))
}

/// Save a document.
///
/// This creates or truncates the destination before writing. If writing fails
/// or is interrupted, the destination can be empty or contain a partial document.
pub fn save<T, U>(path: T, document: &U) -> Result<()>
where
    T: AsRef<Path>,
    U: Node,
{
    let mut file = File::create(path)?;
    file.write_all(&document.to_string().into_bytes())
}

/// Write a document.
pub fn write<T, U>(mut target: T, document: &U) -> Result<()>
where
    T: Write,
    U: Node,
{
    target.write_all(&document.to_string().into_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::{self, Read};
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::node::element::tag::Type;
    use crate::parser::{Event, Parser};

    const TEST_PATH: &str = "tests/fixtures/benton.svg";

    #[test]
    fn open() {
        let mut content = String::new();
        exercise(crate::open(self::TEST_PATH, &mut content).unwrap());
    }

    #[test]
    fn read() {
        let mut content = String::new();
        let mut file = File::open(self::TEST_PATH).unwrap();
        file.read_to_string(&mut content).unwrap();

        exercise(crate::read(&content).unwrap());
    }

    #[test]
    fn write() -> io::Result<()> {
        let document = crate::Document::new().set("width", 10);
        let mut output = Vec::new();

        crate::write(&mut output, &document)?;

        assert_eq!(output, document.to_string().as_bytes());
        Ok(())
    }

    #[test]
    fn save() -> io::Result<()> {
        let document = crate::Document::new().set("width", 10);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("svgkit-save-{}-{stamp}.svg", std::process::id()));
        drop(File::create_new(&path)?);

        let output = crate::save(&path, &document).and_then(|()| fs::read(&path));
        fs::remove_file(&path)?;

        assert_eq!(output?, document.to_string().as_bytes());
        Ok(())
    }

    fn exercise<'l>(mut parser: Parser<'l>) {
        macro_rules! test(
            ($matcher:pat) => (match parser.next().unwrap() {
                $matcher => {}
                _ => unreachable!(),
            });
        );

        test!(Event::Instruction(_));
        test!(Event::Comment(_));
        test!(Event::Declaration(_));
        test!(Event::Tag("svg", Type::Start, _));
        test!(Event::Tag("path", Type::Empty, _));
        test!(Event::Tag("path", Type::Empty, _));
        test!(Event::Tag("path", Type::Empty, _));
        test!(Event::Tag("path", Type::Empty, _));
        test!(Event::Tag("svg", Type::End, _));

        assert!(parser.next().is_none());
    }
}
