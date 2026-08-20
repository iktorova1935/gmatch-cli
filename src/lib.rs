//! gmatch: path glob matching with brace expansion.

pub mod glob;

pub use glob::{expand, GlobError, Matcher, Pattern};
