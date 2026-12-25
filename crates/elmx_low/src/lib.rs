//! The backend's Low IR: first-order functions in A-normal form, the checkers ([`check`],
//! B-I3; [`check_ownership`], B-I6) and the interpreter ([`eval`], B-I4). `elmx_middle`
//! lowers Core to Low and counts its references; the emitter prints Low as C and decides
//! nothing Low has not.

mod check;
mod eval;
mod ir;
mod split;

pub use check::{LowError, check, check_ownership};
pub use eval::{eval, eval_with};
pub use ir::*;
