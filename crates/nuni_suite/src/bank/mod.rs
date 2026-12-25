//! The program bank's generators (architecture: Program bank; plan M5, Bank): from a seed,
//! programs in the header format's directory layout, each frozen once against the oracle and
//! checked against its headers with no oracle after.
//!
//! - `types`: one module of definitions over a union, a record alias, `let`, `case` and `if`,
//!   annotated or not; about half have one planted type error.
//! - `names`: three modules, imports with aliases and `exposing` lists; about half have one
//!   planted unknown, ambiguous, shadowed or unexposed name, or a missing module.
//! - `mutants`: a `types` or `names` program without a planted error, with one of the
//!   negative suite's operators applied to its `Main` module.
//!
//! Program `n` of seed `s` depends on `(s, n)` only, so a bank can be extended without
//! changing the programs it holds.

mod names;
mod types;

use std::path::Path;

use nuni_base::rng::SplitMix64;

use crate::header::TEST_ELM_JSON;
use crate::mutate::{Operator, mutate};

/// A generator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Generator {
    /// Definitions over a union, a record alias, `let`, `case` and `if`.
    Types,
    /// Imports, `exposing` lists and scopes over three modules.
    Names,
    /// One negative operator applied to a `types` or `names` program.
    Mutants,
}

impl Generator {
    /// Every generator.
    pub const ALL: [Generator; 3] = [Generator::Types, Generator::Names, Generator::Mutants];

    /// Its name, the bank's directory.
    pub fn name(self) -> &'static str {
        match self {
            Generator::Types => "types",
            Generator::Names => "names",
            Generator::Mutants => "mutants",
        }
    }

    /// The generator named `name`.
    pub fn of_name(name: &str) -> Option<Generator> {
        Generator::ALL.into_iter().find(|g| g.name() == name)
    }

    /// Program `n` of `seed`.
    pub fn program(self, seed: u64, n: u64) -> Program {
        // One stream per program, so programs are independent of each other.
        let mut rng = SplitMix64::new(seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        rng.next_u64();
        // About half the `types` and `names` programs carry a planted error.
        match self {
            Generator::Types => {
                let plant = rng.below(2) == 0;
                types::program(&mut rng, plant)
            }
            Generator::Names => {
                let plant = rng.below(2) == 0;
                names::program(&mut rng, plant)
            }
            Generator::Mutants => mutant(&mut rng),
        }
    }
}

/// A generated program: its modules, by path under `src/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Each module's path under `src/` and its text.
    pub modules: Vec<(String, String)>,
}

impl Program {
    /// Writes the program as a directory test: `elm.json` (the prelude's application) and
    /// `src/`.
    pub fn write(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir.join("src"))?;
        std::fs::write(dir.join("elm.json"), TEST_ELM_JSON)?;
        for (path, text) in &self.modules {
            std::fs::write(dir.join("src").join(path), text)?;
        }
        Ok(())
    }
}

/// A `types` or `names` program without a planted error, with one operator applied to its
/// `Main` (another operator, or another program, when one does not apply).
fn mutant(rng: &mut SplitMix64) -> Program {
    loop {
        let mut base =
            if rng.below(2) == 0 { types::program(rng, false) } else { names::program(rng, false) };
        let op = Operator::ALL[rng.below(Operator::ALL.len())];
        let Some(main) = base.modules.iter_mut().find(|(p, _)| p == "Main.nuni") else {
            continue;
        };
        if let Some(bytes) = mutate(main.1.as_bytes(), op, rng)
            && let Ok(text) = String::from_utf8(bytes)
        {
            main.1 = text;
            return base;
        }
    }
}

/// A name for the `k`-th fresh binder: no two binders of a program share one (Elm forbids
/// shadowing).
fn fresh(prefix: &str, k: &mut usize) -> String {
    *k += 1;
    format!("{prefix}{k}")
}
