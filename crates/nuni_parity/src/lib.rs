//! The parity harness: everything needed to compare nuni with the official Elm compiler.
//!
//! This crate is a binary with an internal library so that its integration tests can reach
//! the modules. Nothing outside this crate may depend on it.

pub mod docscheck;
pub mod elmbin;
pub mod normtype;
pub mod record;
