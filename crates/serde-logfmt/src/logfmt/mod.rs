/// Serde deserializer and decoding functions.
pub mod de;
/// Errors returned by the decoder.
pub mod error;
/// Raw values that retain their original logfmt representation.
pub mod raw;

pub use de::{from_slice, from_str};
pub use error::Error;
