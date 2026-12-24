//! What a program does with its host (`tests/host/`): each `.elm` file, run under both profiles
//! with what [`PROGRAMS`] gives it, writes its `.out`, where a last line `exit N` stands for an exit
//! code other than 0. The interpreters have no host, so there is nothing to compare them with.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use elmx::toolchain::Profile;
use elmx_driver::Roots;
use elmx_suite::backend::{binary, build, checked};

/// Each program, and what it reads from standard input.
const PROGRAMS: [(&str, &[u8]); 8] = [
    ("Tasks", b""),
    ("Files", b"one\r\ntwo\n\nstop\nrest \xff\nend"),
    ("Network", b""),
    ("Closed", b""),
    ("Mask", b""),
    ("Rename", b""),
    ("Cancel", b""),
    // Needs no host, but is too deep for the interpreters.
    ("Circles", b""),
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A port nothing listens at now.
fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    listener.local_addr().expect("its address").port()
}

#[test]
fn every_host_program_agrees_with_its_out_file() {
    let mut failures = Vec::new();
    for (name, input) in PROGRAMS {
        let source = std::fs::read(repo().join(format!("tests/host/{name}.elm"))).expect("the program");
        let want = std::fs::read_to_string(repo().join(format!("tests/host/{name}.out"))).expect("its .out");
        let built = build(&elmx_suite::load::file(source), Roots::Main);
        let stages = built.stages.as_ref().unwrap_or_else(|| panic!("{name} is rejected"));
        checked(stages).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let c = stages.c.as_ref().expect("checked");
        let dir = repo().join("target/elmx-run/host").join(name);
        for profile in [Profile::Normal, Profile::Sanitize] {
            let program = binary(c, &dir, profile).unwrap_or_else(|e| panic!("{name}: {e}"));
            let files = dir.join("files");
            let _ = std::fs::remove_dir_all(&files);
            std::fs::create_dir_all(&files).expect("a directory");
            let mut child = Command::new("timeout")
                .arg("60")
                .arg(program)
                .args(if name == "Files" { vec!["files".into(), "é".into()] } else { vec![free_port().to_string()] })
                .env("ELMX_TEST", "yes")
                .env("ELMX_MEMORY", "256M")
                .current_dir(&dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("a process");
            child.stdin.take().expect("piped").write_all(input).expect("its input");
            let output = child.wait_with_output().expect("its end");
            let mut got = String::from_utf8_lossy(&output.stdout).into_owned();
            match output.status.code() {
                Some(0) => {}
                Some(code) => got += &format!("exit {code}\n"),
                None => got += &format!("{}\n", output.status),
            }
            if got != want {
                let stderr = String::from_utf8_lossy(&output.stderr);
                failures.push(format!("{name} ({profile:?}):\n--- got\n{got}--- want\n{want}--- stderr\n{stderr}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What the server at `port` answers to `request`, sent in the pieces given, until it closes.
fn answer(port: u16, request: &[&[u8]]) -> Vec<u8> {
    use std::io::Read as _;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the server");
    stream.set_read_timeout(Some(std::time::Duration::from_secs(20))).expect("a limit");
    stream.set_nodelay(true).expect("small writes");
    for piece in request {
        // The server may have refused the request already.
        if stream.write_all(piece).is_err() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let (mut all, mut piece) = (Vec::new(), [0; 65536]);
    while let Ok(n @ 1..) = stream.read(&mut piece) {
        all.extend_from_slice(&piece[..n]);
    }
    all
}

/// The answer's status and body.
fn parts(answer: &[u8]) -> (u32, &[u8]) {
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n");
    let end = end.unwrap_or_else(|| panic!("no head: {:?}", String::from_utf8_lossy(answer)));
    let status = std::str::from_utf8(&answer[9..12]).expect("ASCII").parse().expect("a status");
    (status, &answer[end + 4..])
}

#[test]
fn a_server_answers_refuses_and_ends() {
    let source = std::fs::read(repo().join("tests/host/Server.elm")).expect("the program");
    let built = build(&elmx_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/elmx-run/host/Server");
    for profile in [Profile::Normal, Profile::Sanitize] {
        let program = binary(c, &dir, profile).unwrap_or_else(|e| panic!("{e}"));
        let port = free_port();
        let mut server = Command::new("timeout")
            .args(["100".as_ref(), program.as_os_str(), port.to_string().as_ref()])
            .stderr(Stdio::piped())
            .spawn()
            .expect("a process");
        for _ in 0..500 {
            if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let get = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
        let one = |request: &[&[u8]]| {
            let all = answer(port, request);
            let (status, body) = parts(&all);
            (status, body.to_vec())
        };
        assert_eq!(one(&[get("/").as_bytes()]), (200, b"Hello, World!".to_vec()));
        let named = get("/hello/J%C3%BCrgen?x=1&q=a+b%21");
        assert_eq!(one(&[named.as_bytes()]), (200, "Hello, Jürgen! a b!".as_bytes().to_vec()));
        assert_eq!(one(&[get("/nope").as_bytes()]).0, 404);
        // In pieces that end anywhere.
        let pieces: Vec<&[u8]> = named.as_bytes().chunks(7).collect();
        assert_eq!(one(&pieces).1, "Hello, Jürgen! a b!".as_bytes());

        // Bodies of either framing, larger than any buffer.
        let body: Vec<u8> = (0..1_000_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
        let head = |framing: &str| {
            format!("POST /echo HTTP/1.1\r\nHost: a\r\nConnection: close\r\n{framing}\r\n\r\n")
        };
        let sized = head(&format!("Content-Length: {}", body.len()));
        assert!(one(&[sized.as_bytes(), &body]) == (200, body.clone()), "a sized body");
        let mut chunks = Vec::new();
        for chunk in body.chunks(77_777) {
            chunks.extend(format!("{:x}\r\n", chunk.len()).bytes());
            chunks.extend(chunk);
            chunks.extend(b"\r\n");
        }
        chunks.extend(b"0\r\n\r\n");
        let chunked = head("Transfer-Encoding: chunked");
        assert!(one(&[chunked.as_bytes(), &chunks]) == (200, body.clone()), "a chunked body");

        // Two requests at once, answered in order.
        let two = format!("GET /sum/100 HTTP/1.1\r\nHost: a\r\n\r\n{}", get("/"));
        let both = String::from_utf8(answer(port, &[two.as_bytes()])).expect("text");
        assert_eq!(both.matches("HTTP/1.1 200").count(), 2, "{both}");
        assert!(both.find("5050") < both.find("Hello"), "{both}");

        // What has no clear length, or no meaning, is refused.
        for bad in [
            "GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n",
            "GET / HTTP/1.1\r\n\r\n",
            "\0\u{7f}\r\n\r\n",
        ] {
            assert_eq!(one(&[bad.as_bytes()]).0, 400, "{bad:?}");
        }

        // Requests overlap: fifty that take 300 ms each.
        let started = std::time::Instant::now();
        std::thread::scope(|s| {
            for _ in 0..50 {
                s.spawn(|| assert_eq!(one(&[get("/sleep/300").as_bytes()]).1, b"slept"));
            }
        });
        assert!(started.elapsed().as_secs() < 8, "one after another: {:?}", started.elapsed());

        // A signal, passed on by `timeout`, ends it, a request in progress included; the sanitized
        // one then looks for leaks.
        let waiting = std::thread::spawn(move || answer(port, &[b"GET /sleep/60000 HTTP/1.1\r\nHost: a\r\n\r\n"]));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let killed = Command::new("kill").args(["-TERM", &server.id().to_string()]).status();
        assert!(killed.expect("kill").success());
        server.wait().expect("its end");
        waiting.join().expect("the client");
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut server.stderr.take().expect("piped"), &mut stderr).expect("text");
        assert_eq!(stderr, "", "{profile:?}");
    }
}

#[test]
fn checking_and_building_agree_on_polymorphic_task_entries() {
    use elmx_driver::{Options, Verdict, check};
    for (body, valid) in [
        ("main = Task.fail \"error\"", true),
        ("main : Task x ()\nmain = Task.succeed ()", true),
        ("main : Task comparable ()\nmain = Task.succeed ()", true),
        ("main : Task number ()\nmain = Task.fail 1", false),
        ("main : Task x number\nmain = Task.succeed 1", false),
        ("main : Task a a\nmain = Task.defer (\\_ -> main)", false),
    ] {
        let source = format!("module Main exposing (main)\nimport Task exposing (Task)\n{body}\n");
        let project = elmx_suite::load::file(source.into_bytes());
        let result = check(&project, &Options { threads: 1, ..Options::default() });
        let main = result.modules.iter().find(|m| m.package == project.root).unwrap();
        assert_eq!(main.verdict == Verdict::Accept, valid, "{body}");
        let built = build(&project, Roots::Main);
        let stages = built.stages.expect("type checks before the entry rule");
        if valid {
            assert!(stages.c.is_some(), "{body}");
        } else {
            assert!(stages.mono.is_none(), "{body}");
            assert_eq!(stages.diagnostics.len(), 1);
            assert_eq!(stages.diagnostics[0].code, elmx_base::codes::ENTRY);
        }
    }
}

/// A signal that comes while a cleanup runs lets it end.
#[test]
fn a_signal_does_not_cut_a_cleanup_short() {
    use std::io::{BufRead as _, BufReader, Read as _};
    let source = std::fs::read(repo().join("tests/host/Signal.elm")).expect("the program");
    let built = build(&elmx_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/elmx-run/host/Signal");
    for profile in [Profile::Normal, Profile::Sanitize] {
        let program = binary(c, &dir, profile).unwrap_or_else(|e| panic!("{e}"));
        let mut child = Command::new(program).stdout(Stdio::piped()).spawn().expect("a process");
        let mut out = BufReader::new(child.stdout.take().expect("piped"));
        let (mut first, mut rest) = (String::new(), String::new());
        out.read_line(&mut first).expect("its marker");
        let sent = Command::new("kill").args(["-TERM", &child.id().to_string()]).status();
        assert!(sent.expect("kill").success());
        out.read_to_string(&mut rest).expect("the rest");
        child.wait().expect("its end");
        assert!(!first.is_empty() && !rest.is_empty(), "{profile:?}: {first:?}, {rest:?}");
    }
}
