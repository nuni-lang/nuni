//! Core to Low: the passes between the two IRs. [`monomorphize`] copies each definition per
//! instantiation the roots use, so no type holds a variable; [`specialize`] copies each
//! higher-order function per function it is given; [`simplify`] copies small functions into
//! their callers and works out what is then known; [`lower`] turns monomorphic Core
//! into Low: closure conversion, lambda lifting, A-normal form, slot maps; [`trmc`] makes
//! recursion under constructors a loop; [`early`] reads fields before calls; [`perceus`] counts Low's references; [`settle`] leaves
//! out those nothing needs.

mod arity;
mod builders;
mod early;
mod fuse;
mod hollow;
mod look;
mod lower;
mod mono;
mod optimize;
mod perceus;
mod refill;
mod reuse;
mod same;
mod settle;
mod simplify;
mod specialize;
mod term;
mod trmc;
mod whole;

pub use builders::builders;
pub use early::early;
pub use fuse::fuse;
pub use hollow::hollow;
pub use look::look;
pub use lower::lower;
pub use mono::monomorphize;
pub use optimize::optimize;
pub use perceus::perceus;
pub use refill::refill;
pub use reuse::reuse;
pub use same::same;
pub use settle::{descend, settle};
pub use simplify::{simplify, simplify_last};
pub use specialize::specialize;
pub use trmc::trmc;
pub use whole::whole;
