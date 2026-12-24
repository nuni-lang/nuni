//! Low printed as one C translation unit with its runtime (`runtime/`). Pure: it decides
//! nothing Low has not, and touches no file.

mod c;

pub use c::{RUNTIME, SQLITE_MARK, c};
