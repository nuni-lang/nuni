//! What a program does with its host (`tests/host/`): each `.nuni` file, built in every way and run
//! with what [`PROGRAMS`] gives it, writes its `.out`, where a last line `exit N` stands for an exit
//! code other than 0. The interpreters have no host, so there is nothing to compare them with.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nuni::toolchain::Profile;
use nuni_driver::{Roots, Stages};
use nuni_suite::backend::{EVERY, binary, build, checked, development, side_by_side};

/// Each program, and what it reads from standard input.
const PROGRAMS: [(&str, &[u8]); 52] = [
    ("TakeAndMap", b""),
    ("ParallelValues", b""),
    ("ParallelSharing", b""),
    ("ParallelWork", b""),
    ("ParallelPages", b""),
    ("Compute", b""),
    ("Json", b""),
    ("JsonDerived", b""),
    ("JsonBridges", b""),
    ("JsonNested", b""),
    ("JsonInstances", b""),
    ("JsonBytes", b""),
    ("JsonTexts", include_bytes!("../../../tests/host/JsonTexts.txt")),
    ("Archive", b""),
    ("Crypto", b""),
    ("Compress", b""),
    ("Sqlite", b""),
    ("SqliteStream", b""),
    ("Taken", b""),
    ("Unchanged", b""),
    ("Moved", b""),
    ("Exact", b""),
    ("Nested", b""),
    ("Order", b""),
    ("Unrun", b""),
    ("Acquire", b""),
    ("Once", b""),
    ("Unfinished", b""),
    ("Repeat", b"one\ntwo\n"),
    ("Results", b""),
    ("Tasks", b""),
    ("Chains", b""),
    ("Steps", b""),
    ("StepsByHand", b""),
    ("Children", b""),
    ("Become", b""),
    ("Files", b"one\r\ntwo\n\nstop\nrest \xff\nend"),
    ("Sockets", b""),
    ("Times", b""),
    ("Names", b""),
    ("Texts", b""),
    ("Urls", b""),
    ("Watching", b"no terminal\n"),
    ("Closed", b""),
    ("Streams", b""),
    ("StreamEdges", b""),
    ("ProcessEdges", b""),
    ("Mask", b""),
    ("Rename", b""),
    ("Cancel", b""),
    // Needs no host, but is too deep for the interpreters.
    ("Circles", b""),
    ("Deep", b""),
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
    check_programs(&PROGRAMS);
}

/// Here the .out records stderr and the exit status. Nothing should reach stdout.
#[test]
fn parallel_effects_follow_list_order() {
    for name in ["ParallelLog", "ParallelTodo", "ParallelExit", "ParallelForever"] {
        let (stages, want, dir) = host_program(name);
        let c = stages.c.as_ref().expect("checked");
        let program = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{name}: {e}"));
        for cores in ["1", "2", "12"] {
            for run in 1..=20 {
                let output = Command::new("timeout")
                    .arg("5")
                    .arg(&program)
                    .env("NUNI_CORES", cores)
                    .output()
                    .expect("a process");
                let mut got = String::from_utf8(nuni::toolchain::told(&output.stderr).to_vec()).expect("stderr");
                if !output.status.success() {
                    got += &format!("exit {}\n", output.status.code().expect("exit code"));
                }
                assert!(
                    output.stdout.is_empty(),
                    "{name}, {cores} cores, run {run}: unexpected stdout"
                );
                assert_eq!(got, want, "{name}, {cores} cores, run {run}");
            }
        }
    }
}

/// The time would be far more if each element were looked for from the list's beginning.
#[test]
fn parallel_lists_keep_to_memory_and_time() {
    let (stages, want, dir) = host_program("ParallelLimits");
    let c = stages.c.as_ref().expect("checked");
    let program = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let output = Command::new("timeout")
        .arg("5")
        .arg(&program)
        .env("NUNI_CORES", "4")
        .env("NUNI_MEMORY", "256M")
        .output()
        .expect("a process");
    assert_eq!((&*String::from_utf8_lossy(&output.stdout), output.status.code()), (&*want, Some(0)));
}

/// Not ParallelWork: its recursion is deeper than ThreadSanitizer's own record of calls.
#[test]
fn parallel_lists_have_no_races() {
    for name in ["ParallelValues", "ParallelSharing", "ParallelPages"] {
        agrees_on_six_cores(name);
    }
}

#[test]
fn network_program_agrees_with_its_out_file() {
    check_programs(&[("Network", b"")]);
}

#[test]
fn transfer_program_agrees_with_its_out_file() {
    check_programs(&[("Transfer", b"skip\nabcdef")]);
}

#[test]
fn bodies_program_agrees_with_its_out_file() {
    check_programs(&[("Bodies", b"")]);
}

#[test]
fn forms_program_agrees_with_its_out_file() {
    check_programs(&[("Forms", b"")]);
}

#[test]
fn client_program_agrees_with_its_out_file() {
    check_programs(&[("Client", b"")]);
}

/// The servers of a program such as `tests/host/tls_server.c`, until dropped.
struct TestServer {
    process: std::process::Child,
    ports: Vec<String>,
    /// The certificate to trust.
    root: PathBuf,
}

impl TestServer {
    fn start(name: &str, server: &str) -> TestServer {
        let dir = repo().join("target/nuni-run/host").join(name);
        std::fs::create_dir_all(&dir).expect("a directory");
        let (program, root) = (dir.join(server), dir.join("root.pem"));
        let made = Command::new("cc")
            .args(["-O1", "-pthread", "-o"])
            .arg(&program)
            .arg(repo().join("tests/host").join(server).with_extension("c"))
            .args(["-lssl", "-lcrypto"])
            .status();
        assert!(made.expect("cc").success(), "OpenSSL with its headers has to be installed");
        let mut process = Command::new(program)
            .arg(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a process");
        let mut line = String::new();
        let mut said = std::io::BufReader::new(process.stdout.take().expect("piped"));
        std::io::BufRead::read_line(&mut said, &mut line).expect("its ports");
        TestServer { process, ports: line.split_whitespace().map(str::to_owned).collect(), root }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        // It ends when its input does.
        drop(self.process.stdin.take());
        let _ = self.process.wait();
    }
}

/// What is typed is hidden only while the program asks for it, however that ends.
#[test]
fn a_terminal_hides_what_is_typed() {
    let (stages, _, dir) = host_program("Terminal");
    let program = binary(stages.c.as_ref().expect("checked"), &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let terminal = dir.join("terminal");
    let made = Command::new("cc")
        .args(["-O1", "-o"])
        .arg(&terminal)
        .arg(repo().join("tests/host/terminal.c"))
        .arg("-lutil")
        .status();
    assert!(made.expect("cc").success());
    let size = "typing is hidden\nJust { columns = 91, rows = 33 }\r\nPassword: ";
    for (typed, how, want) in [
        ("secret\n", "", "\r\nJust \"secret\"\r\nthen it is shown\nexit 0\n"),
        ("\u{3}", "", "then it is shown\nsignal 2\n"),
        ("\u{4}", "", "Nothing\r\nthen it is shown\nexit 0\n"),
        ("half", "exit", "then it is shown\nexit 3\n"),
        ("half", "timeout", "then it is shown\nexit 0\n"),
        ("half", "todo", "then it is shown\n"),
    ] {
        let mut run = Command::new("timeout");
        run.arg("10").arg(&terminal).arg(typed).arg(&program);
        if !how.is_empty() {
            run.arg(how);
        }
        let output = run.output().expect("a run");
        let said = String::from_utf8_lossy(&output.stdout);
        let rest = said.strip_prefix(size).unwrap_or_else(|| panic!("{typed:?} {how}: {said:?}"));
        match how {
            "todo" => assert!(rest.contains(want), "{rest:?}"),
            _ => assert_eq!(rest, want, "{typed:?} {how}"),
        }
    }
}

/// Input that cannot be read is not at its end, and a file that is opened does not take the place of a closed output.
#[test]
fn input_that_cannot_be_read_and_closed_descriptors() {
    let (stages, want, dir) = host_program("Input");
    let program = binary(stages.c.as_ref().expect("checked"), &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let run = |how: &str, with: &str| {
        let line = format!("exec timeout 10 \"$0\" {how} {with}");
        let output = Command::new("sh").args(["-c", &line]).arg(&program).current_dir(&dir).output().expect("a run");
        let [out, err] = [output.stdout, output.stderr].map(|b| String::from_utf8(b).expect("text"));
        (out, err, output.status.code())
    };
    for how in ["all", "line", "copy"] {
        let refused = "nuni: cannot read standard input: Is a directory\n";
        assert_eq!(run(how, "</"), ("begins\n".into(), refused.into(), Some(1)), "{how}");
        assert_eq!(run(how, "<&-"), (want.clone(), String::new(), Some(0)), "{how}");
    }
    assert_eq!(run("write", "<&- >&- 2>&-"), (String::new(), String::new(), Some(0)));
    assert_eq!(std::fs::read_to_string(dir.join("written")).expect("the file"), "all of it\n");
}

/// A task that connects ends when it is cancelled, though nobody answers.
#[test]
fn connecting_can_be_cancelled() {
    let (stages, want, dir) = host_program("Silent");
    let program = binary(stages.c.as_ref().expect("checked"), &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let [silent, names] = ["silent", "names.so"].map(|name| dir.join(name));
    for (to, how) in [(&silent, &[][..]), (&names, &["-shared", "-fPIC", "-DNAMES"])] {
        let made = Command::new("cc").args(["-O1", "-o"]).arg(to).args(how).arg(repo().join("tests/host/silent.c")).status();
        assert!(made.expect("cc").success());
    }
    let output = Command::new("timeout")
        .arg("20")
        .args([&silent, &program])
        // A relative path, as that of a socket is short.
        .arg("socket")
        .current_dir(&dir)
        .env("LD_PRELOAD", &names)
        .output()
        .expect("a run");
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!((&*String::from_utf8_lossy(&output.stdout), &*said), (&*want, ""));
}

#[test]
fn tls_program_agrees_with_its_out_file() {
    check_programs(&[("Tls", b"")]);
}

/// Connections that handlers on six cores use in turn, both ways at once.
#[test]
fn cores_share_connections() {
    agrees_on_six_cores_with("TcpShared", &[free_port().to_string()], &[]);
}

/// Tasks on six cores that wait for one item, and are cancelled while they do.
#[test]
fn a_wait_that_came_too_late_is_cancelled() {
    agrees_on_six_cores_with("Contended", &[free_port().to_string()], &[]);
}

/// Connections in TLS that handlers on six cores use in turn.
#[test]
fn cores_share_connections_in_tls() {
    let server = TestServer::start("TlsShared", "tls_server");
    let env = [("SSL_CERT_FILE", server.root.as_os_str())];
    agrees_on_six_cores_with("TlsShared", &server.ports[..1], &env);
}

fn host_program(name: &str) -> (Stages, String, PathBuf) {
    let source = std::fs::read(repo().join(format!("tests/host/{name}.nuni"))).expect("the program");
    let want = std::fs::read_to_string(repo().join(format!("tests/host/{name}.out")))
        .expect("its .out");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let stages = built.stages.unwrap_or_else(|| panic!("{name} is rejected"));
    checked(&stages).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let dir = repo().join("target/nuni-run/host").join(name);
    (stages, want, dir)
}

fn check_programs(programs: &[(&str, &[u8])]) {
    let failures = side_by_side(programs, |&(name, input)| {
        let mut failures = Vec::new();
        let (stages, want, dir) = host_program(name);
        let c = stages.c.as_ref().expect("checked");
        let servers: Vec<TestServer> = match name {
            "Tls" => vec![TestServer::start(name, "tls_server")],
            "Client" => vec![TestServer::start(name, "http_server"), TestServer::start(name, "tls_server")],
            _ => Vec::new(),
        };
        for profile in EVERY {
            let program = match profile {
                Profile::Development => development(stages.parts.as_ref().expect("checked"), &dir),
                Profile::Normal | Profile::Sanitize => binary(c, &dir, profile),
            };
            let program = program.unwrap_or_else(|e| panic!("{name}: {e}"));
            let files = dir.join("files");
            let _ = std::fs::remove_dir_all(&files);
            std::fs::create_dir_all(&files).expect("a directory");
            // On ARM this part of it takes a string of 9 million pushes 3 minutes; x86-64 checks it.
            let slow = cfg!(target_arch = "aarch64") && profile == Profile::Sanitize;
            let mut child = Command::new("timeout")
                .arg("60")
                .arg(program)
                .envs(slow.then_some(("ASAN_OPTIONS", "detect_stack_use_after_return=0")))
                .args(match name {
                    "Files" => vec!["files".into(), "é".into()],
                    "Network" | "Sockets" | "Bodies" | "Forms" | "Transfer" => vec![free_port().to_string()],
                    "Tls" | "Client" => servers.iter().flat_map(|s| s.ports.clone()).collect(),
                    _ => Vec::new(),
                })
                .env("NUNI_TEST", "yes")
                .envs(servers.last().map(|s| ("SSL_CERT_FILE", &s.root)))
                .env("NUNI_MEMORY", if name == "Chains" { "128M" } else { "256M" })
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
            if let Ok(want) = std::fs::read(repo().join(format!("tests/host/{name}.err")))
                && output.stderr != want
            {
                failures.push(format!("{name} ({profile:?}) to stderr:\n{}", String::from_utf8_lossy(&output.stderr)));
            }
            if got != want {
                let stderr = String::from_utf8_lossy(&output.stderr);
                failures.push(format!("{name} ({profile:?}):\n--- got\n{got}--- want\n{want}--- stderr\n{stderr}"));
            }
        }
        failures
    });
    let failures = failures.concat();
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
    let source = std::fs::read(repo().join("tests/host/Server.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Server");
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

        // A large read must leave the start of the next request on this connection intact.
        for size in [65535, 65536, 65537, 1048577] {
            let post = format!("POST /echo HTTP/1.1\r\nHost: a\r\nContent-Length: {size}\r\n\r\n");
            let payload = vec![0xa5; size];
            let mut packet = post.into_bytes();
            packet.extend_from_slice(&payload);
            packet.extend_from_slice(get("/").as_bytes());
            let replies = answer(port, &[&packet]);
            let (status, rest) = parts(&replies);
            assert_eq!(status, 200);
            let next = rest.strip_prefix(payload.as_slice()).expect("the whole body");
            assert!(next.starts_with(b"HTTP/1.1 200 "));
            assert_eq!(parts(next).1, b"Hello, World!");
        }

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

        // A signal, passed on by `timeout`, ends it, a request that takes too long included; the
        // sanitized one then looks for leaks.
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
    use nuni_driver::{Options, Verdict, check};
    for (body, valid) in [
        ("main = Task.fail \"error\"", true),
        ("main : Task x ()\nmain = Task.succeed ()", true),
        ("main : Task comparable ()\nmain = Task.succeed ()", true),
        ("main : Num n => Task n ()\nmain = Task.fail 1", false),
        ("main : Num n => Task x n\nmain = Task.succeed 1", false),
        ("main : Task a a\nmain = Task.defer (\\_ -> main)", false),
    ] {
        let source = format!("module Main exposing (main)\nimport Task exposing (Task)\n{body}\n");
        let project = nuni_suite::load::file(source.into_bytes());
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
            assert_eq!(stages.diagnostics[0].code, nuni_base::codes::ENTRY);
        }
    }
}

/// Starts `program` with a port on `cores` cores, and waits until it listens.
fn server(program: &Path, dir: &Path, port: u16, cores: &str) -> std::process::Child {
    let server = Command::new(program)
        .arg(port.to_string())
        .env("NUNI_CORES", cores)
        .current_dir(dir)
        .stderr(Stdio::piped())
        .spawn()
        .expect("a process");
    for _ in 0..500 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    server
}

fn terminate(server: &std::process::Child) {
    let sent = Command::new("kill").args(["-TERM", &server.id().to_string()]).status();
    assert!(sent.expect("kill").success());
}

/// It ended by itself, and had nothing to say.
fn ended_well(server: std::process::Child, what: &str) {
    let ended = server.wait_with_output().expect("its end");
    let said = String::from_utf8_lossy(&ended.stderr);
    assert_eq!((&*said, ended.status.code()), ("", Some(0)), "{what}");
}

/// A server of connections that is told to stop ends at once, and well: a server ends no other way.
/// A program that is none was interrupted, and ends by the signal.
#[test]
fn only_a_server_ends_well_by_a_signal() {
    use std::os::unix::process::ExitStatusExt as _;
    let listen = "    Tcp.listen (Tcp.config { host = \"127.0.0.1\", port = Maybe.withDefault 0 port }) (\\_ -> Task.sleep (Duration.minutes 1))\n        \
                  |> Task.mapError Net.errorToString\n";
    for (name, does, well) in [("Listen", listen, true), ("Wait", "    if port == Nothing then\n        Task.succeed ()\n\n    else\n        Task.sleep (Duration.minutes 1)\n", false)] {
        let source = format!(
            "module Main exposing (main)\n\nimport Duration\nimport Env\nimport Net\nimport Task exposing (Task)\nimport Tcp\n\n\n\
             main : Task String ()\nmain =\n    let\n        port =\n            List.head Env.arguments |> Maybe.andThen String.toInt\n    in\n{does}"
        );
        let built = build(&nuni_suite::load::file(source.into_bytes()), Roots::Main);
        let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
        let dir = repo().join("target/nuni-run/host").join(name);
        let program = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
        for cores in ["1", "4"] {
            let mut running = if well {
                server(&program, &dir, free_port(), cores)
            } else {
                let one = Command::new(&program).arg("1").env("NUNI_CORES", cores).stderr(Stdio::piped()).spawn();
                std::thread::sleep(std::time::Duration::from_millis(300));
                one.expect("a process")
            };
            terminate(&running);
            if well {
                ended_well(running, name);
            } else {
                assert_eq!(running.wait().expect("its end").signal(), Some(15), "{name}");
            }
        }
    }
}

/// A server that is told to stop answers what it has begun, and waits for nobody who is idle.
#[test]
fn a_server_told_to_stop_ends_what_it_has_begun() {
    use std::io::Read as _;
    use std::time::{Duration, Instant};
    let source = std::fs::read(repo().join("tests/host/Server.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Stop");
    for profile in [Profile::Normal, Profile::Sanitize] {
        let program = binary(c, &dir, profile).unwrap_or_else(|e| panic!("{e}"));
        for cores in ["1", "4"] {
            let what = format!("{profile:?}, {cores} cores");
            let port = free_port();
            let server = server(&program, &dir, port, cores);
            let connect = || {
                let stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the server");
                stream.set_read_timeout(Some(Duration::from_secs(20))).expect("a limit");
                stream
            };
            let idle: Vec<_> = (0..5).map(|_| connect()).collect();
            let mut busy: Vec<_> = (0..5).map(|_| connect()).collect();
            for stream in &mut busy {
                stream.write_all(b"GET /sleep/600 HTTP/1.1\r\nHost: a\r\n\r\n").expect("sent");
            }
            // One whose request is not all there yet.
            let mut half = connect();
            half.write_all(b"GET /sleep/1 HTTP/1.1\r\n").expect("sent");
            std::thread::sleep(Duration::from_millis(200));
            let told = Instant::now();
            terminate(&server);
            std::thread::sleep(Duration::from_millis(100));
            half.write_all(b"Host: a\r\n\r\n").expect("sent");
            for mut stream in busy.into_iter().chain([half]) {
                let mut answer = Vec::new();
                stream.read_to_end(&mut answer).expect("an answer, and the end");
                assert_eq!(parts(&answer), (200, &b"slept"[..]), "{what}");
                let head = String::from_utf8_lossy(&answer).to_lowercase();
                assert!(head.contains("connection: close"), "{what}: {head}");
            }
            for mut stream in idle {
                assert_eq!(stream.read(&mut [0; 9]).expect("the end"), 0, "{what}");
            }
            ended_well(server, &what);
            assert!(told.elapsed() < Duration::from_secs(5), "{what}: {:?}", told.elapsed());
        }
    }
}

/// A database that tasks on four cores use at once, each in its row: every answer is as if it were alone.
#[test]
fn a_database_serves_all_cores() {
    use std::io::Read as _;
    let source = std::fs::read(repo().join("tests/host/Lanes.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Lanes");
    // What to do, and by how much that changes the row.
    const DO: [(&str, i64); 9] = [
        ("get", 0),
        ("add", 1),
        ("handoff", 1),
        ("fail", 0),
        ("tx", 2),
        ("undo", 0),
        ("nest", 1),
        ("cancel", 0),
        ("scan", 0),
    ];
    let lane = |port: u16, lane: u64| {
        let (mut row, mut random) = (0, 0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(lane + 1));
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("the server");
        stream.set_read_timeout(Some(std::time::Duration::from_secs(20))).expect("a limit");
        for step in 0..60 {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let (what, more) = DO[(random % 9) as usize];
            row += more;
            let want = match what {
                "get" | "handoff" | "nest" => row,
                "add" | "tx" => 1,
                _ => 0,
            };
            write!(stream, "GET /{what}/{lane} HTTP/1.1\r\nHost: a\r\n\r\n").expect("sent");
            let mut answer = [0; 1024];
            let n = stream.read(&mut answer).expect("an answer");
            let (status, body) = parts(&answer[..n]);
            assert_eq!((status, &*String::from_utf8_lossy(body)), (200, &*want.to_string()), "{lane}, {step}: {what}");
        }
    };
    for profile in [Profile::Normal, Profile::Sanitize] {
        let program = binary(c, &dir, profile).unwrap_or_else(|e| panic!("{e}"));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("model.db{end}")));
        }
        let port = free_port();
        let server = server(&program, &dir, port, "4");
        std::thread::scope(|s| {
            for i in 0..24 {
                s.spawn(move || lane(port, i));
            }
        });
        terminate(&server);
        ended_well(server, &format!("{profile:?}"));
        assert!(!dir.join("model.db-wal").exists(), "the database is closed");
    }
}

/// A signal that comes while a cleanup runs lets it end.
#[test]
fn a_signal_does_not_cut_a_cleanup_short() {
    use std::io::{BufRead as _, BufReader, Read as _};
    let source = std::fs::read(repo().join("tests/host/Signal.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Signal");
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

/// A signal ends a program that computes, which is never told of it, if not at once.
#[test]
fn a_signal_ends_a_long_computation() {
    use std::io::{BufRead as _, BufReader};
    use std::os::unix::process::ExitStatusExt as _;
    let (stages, _, dir) = host_program("Busy");
    let program = binary(stages.c.as_ref().expect("checked"), &dir, Profile::Normal);
    let mut child = Command::new("timeout")
        .args(["--signal=KILL", "20"])
        .arg(program.unwrap_or_else(|e| panic!("{e}")))
        .stdout(Stdio::piped())
        .spawn()
        .expect("a process");
    let mut first = String::new();
    BufReader::new(child.stdout.take().expect("piped")).read_line(&mut first).expect("its marker");
    std::thread::sleep(std::time::Duration::from_millis(100));
    // To the program: `timeout` would send a signal of its own again.
    let sent = Command::new("pkill").args(["-TERM", "-P", &child.id().to_string()]).status();
    assert!(sent.expect("pkill").success());
    let status = child.wait().expect("its end");
    // `timeout` ends as its program did, by its signal or with what a shell says of it.
    assert!(status.signal() == Some(15) || status.code() == Some(143), "{status:?}");
}

/// Program `normal`, compiled again with ThreadSanitizer.
fn with_thread_sanitizer(normal: &Path) -> PathBuf {
    let races = normal.with_file_name("races");
    let made = Command::new("cc")
        .args(["-O1", "-g", "-w", "-pthread", "-fno-strict-aliasing", "-fsanitize=thread", "-o"])
        .arg(&races)
        .arg(normal.with_extension("c"))
        .arg("-lm")
        // Linked only into what uses them.
        .args(["-Wl,--as-needed", "-lssl", "-lcrypto"])
        .status();
    assert!(made.expect("cc").success());
    races
}

/// Runs program `name` with a port, on six cores: as usual, with ThreadSanitizer and with the
/// sanitizers that find errors and leaks. Each time it writes its `.out`.
fn agrees_on_six_cores(name: &str) {
    agrees_on_six_cores_with(name, &[], &[]);
}

/// The same with more arguments and variables.
fn agrees_on_six_cores_with(name: &str, more: &[String], env: &[(&str, &std::ffi::OsStr)]) {
    let tests = repo().join("tests/host");
    let source = std::fs::read(tests.join(format!("{name}.nuni"))).expect("the program");
    let want = std::fs::read_to_string(tests.join(format!("{name}.out"))).expect("its .out");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host").join(name);
    let normal = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let sanitized = binary(c, &dir, Profile::Sanitize).unwrap_or_else(|e| panic!("{e}"));
    for program in [with_thread_sanitizer(&normal), normal, sanitized] {
        let ran = Command::new("timeout")
            .arg("100")
            .arg(&program)
            .arg(free_port().to_string())
            .args(more)
            .env("NUNI_CORES", "6")
            .envs(env.iter().copied())
            .output()
            .expect("a run");
        let said = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr), ran.status.code());
        assert_eq!((&*said.0, &*said.1, said.2), (&*want, "", Some(0)), "{program:?}");
    }
}

/// What a calculation on another thread reads is used and changed meanwhile, and a server may end before it does.
#[test]
fn calculations_share_what_they_are_given() {
    agrees_on_six_cores("Compute");
}

#[test]
fn servers_calculate_beside_their_requests() {
    agrees_on_six_cores("ComputeServer");
}

/// Servers on several cores begun and cancelled again and again, with connections in all states.
#[test]
fn servers_begin_and_end_without_a_trace() {
    agrees_on_six_cores("Again");
}

/// Items that tasks on all cores put and take, also if they give up, come out once and in order.
#[test]
fn channels_lose_no_item() {
    agrees_on_six_cores("Channels");
}

/// Cells changed by many tasks on all cores lose no change, and leave nothing behind.
#[test]
fn cells_lose_no_change() {
    agrees_on_six_cores("Cells");
}

/// A server on five cores whose handlers read top-level values of every shape, a captured
/// dictionary, functions, a piece of a string and an open file: it answers as on one core, and
/// neither ThreadSanitizer nor the sanitized profile finds anything.
#[test]
fn cores_share_nothing_that_changes() {
    let source = std::fs::read(repo().join("tests/host/Shared.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Shared");
    let normal = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    let sanitized = binary(c, &dir, Profile::Sanitize).unwrap_or_else(|e| panic!("{e}"));
    let races = with_thread_sanitizer(&normal);

    let paths: Vec<String> = (0..60).map(|i| format!("/all/{i}")).chain(["/file".into(), "/print".into()]).collect();
    // The handlers capture the port's digits, so all of these have the same.
    let port = free_port();
    let run = |program: &Path, cores: &str, clients: usize| -> Vec<Vec<u8>> {
        let mut server = Command::new("timeout")
            .args(["100".as_ref(), program.as_os_str(), port.to_string().as_ref()])
            .env("NUNI_CORES", cores)
            .current_dir(&dir)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("a process");
        for _ in 0..500 {
            if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let ask = |path: &String| {
            let request = format!("GET {path} HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
            answer(port, &[request.as_bytes()])
        };
        let all: Vec<Vec<Vec<u8>>> = std::thread::scope(|s| {
            let clients: Vec<_> = (0..clients).map(|_| s.spawn(|| paths.iter().map(ask).collect())).collect();
            clients.into_iter().map(|c| c.join().expect("a client")).collect()
        });
        let killed = Command::new("kill").args(["-TERM", &server.id().to_string()]).status();
        assert!(killed.expect("kill").success());
        server.wait().expect("its end");
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut server.stderr.take().expect("piped"), &mut stderr).expect("text");
        assert_eq!(stderr, "", "{program:?}");
        assert!(all.iter().all(|answers| *answers == all[0]), "{program:?}: answers differ");
        all.into_iter().next().expect("a client")
    };
    let want = run(&normal, "1", 1);
    assert!(want.iter().all(|a| a.starts_with(b"HTTP/1.1 200")));
    for program in [&normal, &races, &sanitized] {
        assert!(run(program, "5", 24) == want, "{program:?}");
    }
}

/// Eight cores that each have built and dropped a large value keep little of its memory, print whole
/// lines, and cannot close a file of the thread that has the server.
#[test]
fn cores_keep_to_limits_lines_and_files() {
    let source = std::fs::read(repo().join("tests/host/Cores.nuni")).expect("the program");
    let built = build(&nuni_suite::load::file(source), Roots::Main);
    let c = built.stages.as_ref().and_then(|s| s.c.as_ref()).expect("a program");
    let dir = repo().join("target/nuni-run/host/Cores");
    let normal = binary(c, &dir, Profile::Normal).unwrap_or_else(|e| panic!("{e}"));
    for files in ["1024", "36"] {
        let ran = Command::new("sh")
            .args(["-c", "ulimit -n $1; exec timeout 100 \"$0\" \"$2\""])
            .arg(&normal)
            .args([files, &free_port().to_string()])
            .env("NUNI_CORES", "8")
            .env("NUNI_MEMORY", "400M")
            .current_dir(&dir)
            .output()
            .expect("a run");
        assert_eq!((String::from_utf8_lossy(&ran.stderr), ran.status.code()), ("".into(), Some(0)));
        let text = String::from_utf8(ran.stdout).expect("text");
        let (lines, end) = text.split_at(text.rfind("open ").expect("the last line"));
        assert_eq!(lines.lines().count(), 8 * 2000);
        assert!(lines.lines().all(|l| l == "0123456789"), "lines of cores are mixed");
        let peak: usize = end.trim().rsplit(' ').next().and_then(|n| n.parse().ok()).expect("a number");
        assert!(peak < 300_000, "{peak} KB at most");
    }
}
