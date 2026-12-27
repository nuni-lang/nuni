//! The C compiler and the compiled program: the flag lists,
//! `$NUNI_CC`, compiling, and reading a run's exit back as an [`Outcome`]. Std-only, beside the
//! runtime it compiles; the CLI and the suite call it, the driver never does.

mod cache;
mod parts;
mod vendored;

pub use cache::cache as cache_dir;
pub use parts::compile_parts;

use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nuni_core::{Outcome, Trap};

/// How a program is compiled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Profile {
    /// Optimized. Objects are read as headers and as words alike, so strict aliasing is off;
    /// no floating-point operations are fused.
    Normal,
    /// Compiled in little time, for a program in parts ([`compile_parts`]).
    Development,
    /// AddressSanitizer and UndefinedBehaviorSanitizer; the top-level values are released at
    /// exit (`NUNI_CHECK`).
    Sanitize,
}

impl Profile {
    /// The compiler flags.
    pub fn flags(self) -> impl Iterator<Item = &'static str> {
        const COMMON: [&str; 7] = [
            "-std=c11",
            "-pthread",
            "-fstack-clash-protection",
            "-fno-strict-aliasing",
            "-ffp-contract=off",
            // A constant's count of 0 keeps it from being freed or grown, which gcc cannot see.
            "-Wno-free-nonheap-object",
            // gcc 16.2 takes an argument that is 65536 at one call and 0 at others to be always 0
            // (tests/host/Files.nuni).
            "-fno-ipa-vrp",
        ];
        let own: &[&str] = match self {
            // Without the second, where a hot loop lands decides its speed: 30 % of bench Points. With the last two
            // the runtime's functions are put in place where they are used although the generated ones are large:
            // 9 % of Lines, 7 % of Binary.
            Profile::Normal => &[
                "-O2",
                "-falign-loops=32",
                "--param=max-inline-insns-single=200",
                "--param=inline-min-speedup=15",
            ],
            // A call in tail position reuses its caller's frame, as in the other profiles.
            Profile::Development => &["-O1", "-foptimize-sibling-calls"],
            Profile::Sanitize => &[
                "-O1",
                "-g",
                "-fsanitize=address,undefined",
                "-fno-sanitize-recover=all",
                "-DNUNI_CHECK",
            ],
        };
        own.iter().copied().chain(COMMON)
    }
}

/// Links what walks the stack of a program that stops into it, so that it needs no more than the C library to run.
const UNWINDER: &str = "-static-libgcc";

/// The C compiler: `$NUNI_CC`, or `cc`.
pub fn cc() -> OsString {
    std::env::var_os("NUNI_CC").unwrap_or_else(|| "cc".into())
}

/// Why compiling failed.
#[derive(Debug)]
pub enum CompileError {
    /// The C file could not be written or the compiler could not be started.
    Io(std::io::Error),
    /// The compiler failed: its stderr.
    Compiler(String),
    /// The program uses `Tls`, and OpenSSL is not installed for the compiler to find.
    NoOpenSsl,
}

/// Compiles C program `c`, written to `source`, to binary `out` under `profile`, linked with
/// the C math library.
pub fn compile(c: &str, source: &Path, out: &Path, profile: Profile) -> Result<(), CompileError> {
    cc_on(c, source, profile, &["-o".as_ref(), out.as_os_str(), "-lm".as_ref()])
}

/// Checks C program `c`, written to `source`, as [`compile`] would under the normal profile,
/// without generating code (`-fsyntax-only`).
pub fn check_syntax(c: &str, source: &Path) -> Result<(), CompileError> {
    cc_on(c, source, Profile::Normal, &["-fsyntax-only".as_ref()])
}

/// Runs the C compiler under `profile` on C program `c`, written to `source`, with `args`.
fn cc_on(c: &str, source: &Path, profile: Profile, args: &[&OsStr]) -> Result<(), CompileError> {
    std::fs::write(source, c).map_err(CompileError::Io)?;
    let mut all: Vec<OsString> = vec![source.into()];
    let beside = source.parent().unwrap_or(Path::new("."));
    let linked = vendored::linked(vendored::uses_of(c), profile, beside)?;
    all.extend(linked.includes);
    // An object among the arguments is one to link.
    if args.contains(&"-o".as_ref()) {
        all.push(UNWINDER.into());
        all.extend(linked.objects);
    }
    all.extend(args.iter().map(OsString::from));
    run_cc(profile, &all)
}

/// Links `objects` to binary `out`.
fn link(profile: Profile, objects: &[OsString], out: &Path) -> Result<(), CompileError> {
    let mut args = objects.to_vec();
    args.extend(["-o".into(), out.into(), UNWINDER.into(), "-lm".into()]);
    run_cc(profile, &args)
}

/// Runs the C compiler under `profile` with `args`.
fn run_cc(profile: Profile, args: &[OsString]) -> Result<(), CompileError> {
    let output =
        Command::new(cc()).args(profile.flags()).args(args).output().map_err(CompileError::Io)?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        // Its header if it is missing, or its library.
        let missing = ["openssl/bio.h", "-lssl", "-lcrypto"].iter().any(|name| stderr.contains(name));
        Err(if missing { CompileError::NoOpenSsl } else { CompileError::Compiler(stderr) })
    }
}

/// What a run of a compiled program did, from its exit and output: its output and the trap
/// its exit code and stderr report; or why the exit is no outcome (a signal, an unknown
/// code, or stderr not matching the code), which is always a failure. Where the trap was may differ
/// from one way of compiling to the other, and is left out.
pub fn classify(status: ExitStatus, stdout: Vec<u8>, stderr: &[u8]) -> Result<Outcome, String> {
    let Some(code) = status.code() else {
        return Err(format!("killed: {status}; stderr: {}", String::from_utf8_lossy(stderr)));
    };
    if code == 0 {
        return Ok(Outcome { output: stdout, trap: None });
    }
    let message = [&b"nuni: trap todo: "[..], b"nuni: trap out-of-range: "].iter().find_map(|kind| stderr.strip_prefix(*kind));
    let message = message.map_or(&b""[..], |rest| told(rest).strip_suffix(b"\n").unwrap_or(rest)).to_vec();
    let Some(trap) = Trap::from_exit(code, message) else {
        return Err(format!("exit {code}; stderr: {}", String::from_utf8_lossy(stderr)));
    };
    if told(stderr) != [trap.line(), b"\n".to_vec()].concat() {
        return Err(format!("exit {code} with stderr {:?}", String::from_utf8_lossy(stderr)));
    }
    Ok(Outcome { output: stdout, trap: Some(trap) })
}

/// What a program that stopped says before the functions it was in.
pub fn told(stderr: &[u8]) -> &[u8] {
    let at = stderr.windows(6).position(|w| w == b"\n  in ").map_or(stderr.len(), |at| at + 1);
    &stderr[..at]
}

/// Runs `program`, a compiled program's command, and classifies how it ended; a run past
/// `limit` is killed, and is no outcome.
pub fn run(program: &mut Command, limit: Duration) -> Result<Outcome, String> {
    let output = output_within(program, limit)?;
    classify(output.status, output.stdout, &output.stderr)
}

/// Runs `command` with stdin closed and its stdout and stderr read as it runs, so a full pipe
/// never blocks it; a command still running after `limit` is killed, an error.
pub fn output_within(command: &mut Command, limit: Duration) -> Result<Output, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run {:?}: {e}", command.get_program()))?;
    let stdout = drain(child.stdout.take().expect("piped"));
    let stderr = drain(child.stderr.take().expect("piped"));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("ran past {limit:?}"));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let read = |t: JoinHandle<std::io::Result<Vec<u8>>>| {
        t.join().expect("a reader").map_err(|e| e.to_string())
    };
    Ok(Output { status, stdout: read(stdout)?, stderr: read(stderr)? })
}

/// Reads `stream` to its end on a thread of its own, so a program that fills a pipe never
/// blocks the wait for it.
fn drain(mut stream: impl Read + Send + 'static) -> JoinHandle<std::io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).map(|_| bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_past_its_limit_is_killed_and_an_error() {
        let started = Instant::now();
        let ran = output_within(Command::new("sleep").arg("30"), Duration::from_millis(200));
        assert_eq!(ran.map(|o| o.status), Err("ran past 200ms".to_owned()));
        assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
    }

    #[test]
    fn a_command_within_its_limit_gives_its_output() {
        let mut echo = Command::new("sh");
        echo.args(["-c", "echo out; echo err >&2; exit 3"]);
        let ran = output_within(&mut echo, Duration::from_secs(30)).expect("runs");
        assert_eq!(
            (ran.status.code(), &ran.stdout[..], &ran.stderr[..]),
            (Some(3), &b"out\n"[..], &b"err\n"[..])
        );
    }
}
