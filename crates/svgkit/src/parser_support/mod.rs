mod error;
mod reader;

pub use self::error::Error;
pub use self::reader::Reader;

/// The result of parsing SVG markup.
pub type Result<T> = std::result::Result<T, Error>;
