//! Low printed as one C translation unit with its runtime (`runtime/`). Pure: it decides
//! nothing Low has not, and touches no file.

mod c;
mod parts;

pub use c::{CRYPTO_MARK, DEFLATE_MARK, RUNTIME, SQLITE_MARK, TLS_MARK, Uses, ZSTD_MARK, c};
pub use parts::{HEADER, Parts, Runtime, parts, split_runtime};
