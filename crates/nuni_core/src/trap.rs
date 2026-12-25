//! Traps: how a run stops early, one table for every way of running a program (`docs/language.md`,
//! *What stops a program*). Semantic traps are the program's meaning and are compared exactly;
//! resource traps say only that a limit was hit, and make a comparison inconclusive.

/// Why a run stopped early.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trap {
    /// Integer overflow: `+ - * ^`, `negate` and `abs` at the minimum, `minInt // -1`; and a
    /// `Float` rounded to no `Int` (NaN, an infinity, a value outside `Int`).
    Overflow,
    /// `//` or `modBy` by zero, and `0 ^ n` for a negative `n`.
    DivisionByZero,
    /// `Debug.todo`, with its message.
    Todo(Vec<u8>),
    /// A `case` no branch matches (a trusted dependency's; a checked root has none).
    IncompleteMatch,
    /// `==` on functions.
    FunctionEquality,
    /// The call stack's depth limit (resource).
    Stack,
    /// Live data past the memory limit (resource).
    OutOfMemory,
    /// The interpreters' step limit (resource; the binary has none).
    Fuel,
    /// An interpreter met code it cannot run, such as a primitive missing from its table: a
    /// limit of nuni, never the program's meaning (the binary has none).
    Internal(String),
}

impl Trap {
    /// Whether the trap reports a limit of the run rather than the program's meaning.
    pub fn is_resource(&self) -> bool {
        matches!(self, Trap::Stack | Trap::OutOfMemory | Trap::Fuel)
    }

    /// The line the binary prints on stderr: `nuni: trap <kind>`.
    pub fn line(&self) -> Vec<u8> {
        let kind: &[u8] = match self {
            Trap::Overflow => b"overflow",
            Trap::DivisionByZero => b"division-by-zero",
            Trap::Todo(message) => return [b"nuni: trap todo: ", &message[..]].concat(),
            Trap::IncompleteMatch => b"incomplete-match",
            Trap::FunctionEquality => b"function-equality",
            Trap::Stack => b"stack",
            Trap::OutOfMemory => b"out-of-memory",
            Trap::Fuel => b"fuel",
            Trap::Internal(why) => return format!("nuni: internal error: {why}").into_bytes(),
        };
        [b"nuni: trap ", kind].concat()
    }

    /// The binary's exit status for the trap; the interpreters' own have none.
    pub fn exit_code(&self) -> Option<i32> {
        Some(match self {
            Trap::Overflow => 10,
            Trap::DivisionByZero => 11,
            Trap::Todo(_) => 12,
            Trap::IncompleteMatch => 13,
            Trap::FunctionEquality => 14,
            Trap::Stack => 20,
            Trap::OutOfMemory => 21,
            Trap::Fuel | Trap::Internal(_) => return None,
        })
    }

    /// The trap whose exit status is `code` ([`Trap::exit_code`] inverted), with `todo` as
    /// its message if it is `Debug.todo`'s.
    pub fn from_exit(code: i32, todo: Vec<u8>) -> Option<Trap> {
        let binary = [
            Trap::Overflow,
            Trap::DivisionByZero,
            Trap::Todo(todo),
            Trap::IncompleteMatch,
            Trap::FunctionEquality,
            Trap::Stack,
            Trap::OutOfMemory,
        ];
        binary.into_iter().find(|t| t.exit_code() == Some(code))
    }
}

/// What a run did: its output, and the trap that stopped it, if one did.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Outcome {
    /// Everything printed on stdout.
    pub output: Vec<u8>,
    /// The trap.
    pub trap: Option<Trap>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_exit_code_names_its_trap_back() {
        let traps = [
            Trap::Overflow,
            Trap::DivisionByZero,
            Trap::Todo(b"later".to_vec()),
            Trap::IncompleteMatch,
            Trap::FunctionEquality,
            Trap::Stack,
            Trap::OutOfMemory,
        ];
        for trap in traps {
            let code = trap.exit_code().expect("a binary's trap");
            assert_eq!(Trap::from_exit(code, b"later".to_vec()), Some(trap));
        }
        for code in [0, 1, 15, 22, 139] {
            assert_eq!(Trap::from_exit(code, Vec::new()), None, "{code}");
        }
    }
}
