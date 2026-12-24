//! Core to Low: the passes between the two IRs. [`monomorphize`] copies each definition per
//! instantiation the roots use, so no type holds a variable; [`specialize`] copies each
//! higher-order function per function it is given; [`simplify`] copies small functions into
//! their callers and works out what is then known; [`lower`] turns monomorphic Core
//! into Low: closure conversion, lambda lifting, A-normal form, slot maps; [`trmc`] makes
//! recursion under constructors a loop; [`perceus`] counts Low's references.

mod fuse;
mod lower;
mod mono;
mod optimize;
mod perceus;
mod reuse;
mod simplify;
mod specialize;
mod term;
mod trmc;

pub use fuse::fuse;
pub use lower::lower;
pub use mono::monomorphize;
pub use optimize::optimize;
pub use perceus::perceus;
pub use reuse::reuse;
pub use simplify::simplify;
pub use specialize::specialize;
pub use trmc::trmc;
