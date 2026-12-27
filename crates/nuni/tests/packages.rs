//! `nuni add`, `remove`, `update` and `tree`, and programs with packages. The repositories are
//! directories: nothing here uses the network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Place {
    /// A directory with the program `app` in it.
    fn new(name: &str) -> Place {
        let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let dir = tmp.join(format!("packages-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let place = Place(dir);
        place.write("app/nuni.toml", "# The app.\n[project]\nname = \"app\"\n");
        place.write("app/src/Main.nuni", "module Main exposing (main)\n\nmain = \"\"\n");
        place
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn git(&self, name: &str, args: &[&str]) {
        let set = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        let mut git = Command::new("git");
        git.arg("-C").arg(self.0.join(name)).args(set).args(["-c", "tag.gpgsign=false"]).args(args);
        let out = git.output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// Version `version` of `me/hello`, whose `Hello.text` is `body`; its address.
    fn hello(&self, version: &str, body: &str) -> String {
        self.write("hello/nuni.toml", "[project]\nname = \"me/hello\"\nexposed = [\"Hello\"]\n");
        self.write(
            "hello/src/Hello.nuni",
            &format!("module Hello exposing (text)\n\ntext = {body}\n"),
        );
        if !self.0.join("hello/.git").exists() {
            self.git("hello", &["init", "-q"]);
        }
        self.git("hello", &["add", "-A"]);
        self.git("hello", &["commit", "-qm", "a version"]);
        if !version.is_empty() {
            self.git("hello", &["tag", version]);
        }
        format!("file://{}/hello", self.0.display())
    }

    /// `nuni` in `app`: its output, its messages and its status.
    fn nuni(&self, args: &[&str]) -> (String, String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_nuni"))
            .args(args)
            .current_dir(self.0.join("app"))
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .output()
            .unwrap();
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (text(&out.stdout), text(&out.stderr), out.status.code().unwrap())
    }

    /// What `nuni` in `app` writes if all is well.
    fn ok(&self, args: &[&str]) -> String {
        let (out, err, code) = self.nuni(args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        out
    }

    /// Why it does not work.
    fn fails(&self, args: &[&str]) -> String {
        let (out, err, code) = self.nuni(args);
        assert_ne!(code, 0, "{args:?}: {out}{err}");
        err
    }
}

const MAIN: &str = "module Main exposing (main)\n\nimport Hello\n\nmain = Hello.text\n";

#[test]
fn a_package_from_its_first_version_to_the_last() {
    let p = Place::new("git");
    let url = p.hello("1.0.0", "\"one\"");
    assert_eq!(p.ok(&["add", &url]), "Added me/hello 1.0.0. Its modules: Hello.\n");
    p.write("app/src/Main.nuni", MAIN);
    assert_eq!(p.ok(&["run"]), "one\n");
    // A new version changes nothing until it is asked for.
    p.hello("1.1.0", "\"two\"");
    p.hello("2.0.0", "\"three\"");
    assert_eq!(p.ok(&["run"]), "one\n");
    let out = p.ok(&["update"]);
    assert!(out.starts_with("me/hello 1.0.0 -> 1.1.0\nme/hello 2.0.0 is there too"), "{out}");
    assert_eq!(p.ok(&["run"]), "two\n");
    assert!(p.ok(&["update", "me/hello"]).starts_with("Everything is up to date.\n"));
    assert!(p.fails(&["update", "me/other"]).contains("no dependency"));
    assert_eq!(p.ok(&["tree"]), "app\n  me/hello 1.1.0\n");
    p.ok(&["add", &url]);
    assert_eq!(p.ok(&["run"]), "three\n");
    p.ok(&["add", &url, "v1.0.0"]);
    assert_eq!(p.ok(&["run"]), "one\n");
    assert!(p.fails(&["add", &url, "7.0.0"]).contains("has no version 7.0.0"));
    // What was written stays, and a manifest changed by hand needs its lock.
    let manifest = p.read("app/nuni.toml");
    assert!(manifest.starts_with("# The app.\n[project]\n"), "{manifest}");
    p.write("app/nuni.toml", &manifest.replace("1.0.0", "1.1.0"));
    assert!(p.fails(&["check"]).contains("nuni update --lock"));
    assert_eq!(p.ok(&["update", "--lock"]), "");
    assert_eq!(p.ok(&["run"]), "two\n");
    // On another machine.
    fs::remove_dir_all(p.0.join("cache/nuni/packages")).unwrap();
    let (out, err, _) = p.nuni(&["check"]);
    assert_eq!(out, "No errors in 1 module.\n");
    assert!(err.starts_with("nuni: fetching me/hello from file://"), "{err}");
    // Its last trace goes with it.
    p.write("app/src/Main.nuni", "module Main exposing (main)\n\nmain = \"\"\n");
    assert_eq!(p.ok(&["remove", "me/hello"]), "Removed me/hello.\n");
    assert!(!p.0.join("app/nuni.lock").exists() && !p.read("app/nuni.toml").contains("hello"));
    assert!(p.fails(&["remove", "me/hello"]).contains("me/hello"));
}

#[test]
fn a_package_says_which_nuni_it_needs() {
    let p = Place::new("needs");
    let url = p.hello("0.1.0", "\"one\"");
    let later = |version: &str| {
        p.write(
            "hello/nuni.toml",
            "[project]\nname = \"me/hello\"\nnuni = \"99.0.0\"\nexposed = [\"Hello\"]\nnew-key = 1\n",
        );
        p.git("hello", &["commit", "-qam", "for a later nuni"]);
        p.git("hello", &["tag", version]);
    };
    p.hello("0.1.1", "\"two\"");
    later("0.1.2");
    let needs = "needs nuni 99.0.0 or later";
    let out = p.ok(&["add", &url]);
    let there = format!("me/hello 0.1.2 is there too, and {needs}.\n");
    assert_eq!(out, format!("Added me/hello 0.1.1. Its modules: Hello.\n{there}"));
    assert!(p.fails(&["add", &url, "0.1.2"]).contains(needs));
    p.ok(&["add", &url, "0.1.0"]);
    assert_eq!(p.ok(&["update"]), format!("me/hello 0.1.0 -> 0.1.1\n{there}"));
    assert_eq!(p.ok(&["update"]), format!("Everything is up to date.\n{there}"));
    // Before 1.0.0 the second number is what the first is later.
    p.hello("0.2.0", "\"three\"");
    let out = p.ok(&["update"]);
    assert!(
        out.starts_with("Everything is up to date.\n")
            && out.contains("me/hello 0.2.0 is there too: `nuni add"),
        "{out}"
    );
    // Whoever wrote the manifest by hand is told too, and so is one with a project for a later one.
    let manifest = p.read("app/nuni.toml");
    p.write("app/nuni.toml", &manifest.replace("0.1.1", "0.1.2"));
    let err = p.fails(&["update", "--lock"]);
    assert!(
        err.contains(&format!("me/hello {needs}, and this is 0.")) && !err.contains("nuni.toml"),
        "{err}"
    );
    p.write("app/nuni.toml", "[project]\nname = \"app\"\nnuni = \"99.0.0\"\nnew-key = 1\n");
    p.write("app/tests/HelloTest.nuni", "");
    for command in ["check", "run", "test", "build"] {
        let err = p.fails(&[command]);
        assert!(
            err.contains(&format!("app {needs}")) && !err.contains("new-key"),
            "{command}: {err}"
        );
    }
}

#[test]
fn what_goes_wrong_leaves_things_as_they_were() {
    let p = Place::new("wrong");
    let url = p.hello("1.0.0", "\"one\"");
    p.write("app/src/Main.nuni", MAIN);
    p.ok(&["add", &url]);
    // Files in the cache that were changed or are gone are fetched again.
    let cache = p.0.join("cache/nuni/packages/me/hello");
    let commit = fs::read_dir(&cache).unwrap().map(|e| e.unwrap().path()).find(|p| p.is_dir());
    let source = commit.unwrap().join("src/Hello.nuni");
    fs::write(&source, "module Hello exposing (text)\n\ntext = \"changed\"\n").unwrap();
    assert_eq!(p.ok(&["run"]), "one\n");
    fs::remove_dir_all(source.parent().unwrap()).unwrap();
    assert_eq!(p.ok(&["run"]), "one\n");
    // Or, if that cannot be done, not used.
    let place = source.parent().unwrap().parent().unwrap();
    let writable = |is: bool| {
        let mut mode = fs::metadata(place).unwrap().permissions();
        mode.set_readonly(!is);
        fs::set_permissions(place, mode).unwrap();
    };
    fs::write(&source, "module Hello exposing (text)\n\ntext = \"changed\"\n").unwrap();
    writable(false);
    if fs::write(place.join("probe"), "").is_err() {
        assert!(p.fails(&["run"]).contains("cannot be replaced"));
    }
    writable(true);
    assert_eq!(p.ok(&["run"]), "one\n");
    // A lock that cannot be read is not taken for an empty one.
    let lock = p.read("app/nuni.lock");
    p.write("app/nuni.lock", &format!("{lock}<<<<<<< HEAD\n"));
    p.write("other/nuni.toml", "[project]\nname = \"me/other\"\nexposed = [\"Other\"]\n");
    p.write("other/src/Other.nuni", "module Other exposing (x)\n\nx = 1\n");
    assert!(p.fails(&["add", "../other"]).contains("Mend it, or delete it"));
    p.write("app/nuni.lock", &lock);
    // A manifest that may not be written.
    let manifest = p.0.join("app/nuni.toml");
    let mode = |readonly| {
        let mut mode = fs::metadata(&manifest).unwrap().permissions();
        mode.set_readonly(readonly);
        fs::set_permissions(&manifest, mode).unwrap();
    };
    mode(true);
    if fs::OpenOptions::new().append(true).open(&manifest).is_err() {
        assert!(p.fails(&["remove", "me/hello"]).contains("nuni.toml"));
        assert_eq!(p.ok(&["run"]), "one\n");
    }
    mode(false);
    let names = |dir: &str| fs::read_dir(p.0.join(dir)).unwrap().count();
    assert_eq!(names("app"), 4, "nuni.toml, nuni.lock, src and .nuni");
    // What was asked for and what it is.
    p.hello("1.1.0", "\"two\"");
    let needs =
        format!("[dependencies]\n\"me/hello\" = {{ git = \"{url}\", version = \"1.1.0\" }}\n");
    p.write("other/nuni.toml", &(p.read("other/nuni.toml") + &needs));
    p.ok(&["add", "../other"]);
    let out = p.ok(&["add", &url, "1.0.0"]);
    assert!(out.starts_with("Added me/hello 1.0.0, which is 1.1.0 here"), "{out}");
}

#[test]
fn what_cannot_be_added_changes_nothing() {
    let p = Place::new("refused");
    let before = p.read("app/nuni.toml");
    p.write("empty/README", "");
    p.write("other/nuni.toml", "[project]\nname = \"me/other\"\n");
    assert!(p.fails(&["add", "../empty"]).contains("nuni.toml"));
    assert!(p.fails(&["add", "../other"]).contains("exposes no modules"));
    assert!(p.fails(&["add", "../nothing"]).contains("is no directory"));
    assert!(p.fails(&["add", "--upload-pack=touch x"]).contains("add:"));
    assert!(p.fails(&["add", "ext::sh -c true"]).contains("add:"));
    let missing = format!("file://{}/missing", p.0.display());
    assert!(p.fails(&["add", &missing]).contains("git:"));
    assert_eq!(p.read("app/nuni.toml"), before);
    // Without a version there is a commit.
    let url = p.hello("", "\"now\"");
    let out = p.ok(&["add", &url]);
    assert!(out.contains("at commit"), "{out}");
    p.write("app/src/Main.nuni", MAIN);
    assert_eq!(p.ok(&["run"]), "now\n");
}

#[test]
fn a_package_of_another_uses_no_debug() {
    let p = Place::new("debug");
    let url = p.hello("1.0.0", "Debug.toString 1");
    p.write("app/src/Main.nuni", MAIN);
    p.ok(&["add", &url]);
    let err = p.fails(&["check"]);
    assert!(err.contains("DEBUG IN A PACKAGE") && err.contains("Hello.nuni:3:8"), "{err}");
    // In a directory one works on it.
    assert_eq!(p.ok(&["add", "../hello"]), "Added me/hello from ../hello. Its modules: Hello.\n");
    assert_eq!(p.ok(&["run"]), "1\n");
    assert!(!p.0.join("app/nuni.lock").exists());
}

#[test]
fn names_that_clash_and_packages_for_tests() {
    let p = Place::new("names");
    p.hello("1.0.0", "\"hello\"");
    p.write("hi/nuni.toml", "[project]\nname = \"me/hi\"\nexposed = [\"Hello\"]\n");
    p.write("hi/src/Hello.nuni", "module Hello exposing (text)\n\ntext = \"hi\"\n");
    p.ok(&["add", "../hello"]);
    p.ok(&["add", "../hi"]);
    assert!(p.fails(&["check"]).contains("modules = { Hello = \"OtherHello\" }"));
    let manifest = p.read("app/nuni.toml");
    let renamed = "\"../hi\", modules = { Hello = \"Hi\" }";
    p.write("app/nuni.toml", &manifest.replace("\"../hi\"", renamed));
    p.write(
        "app/src/Main.nuni",
        "module Main exposing (main)\n\nimport Hello\nimport Hi\n\nmain = Hello.text ++ Hi.text\n",
    );
    assert_eq!(p.ok(&["run"]), "hellohi\n");
    assert_eq!(p.ok(&["run", "--release"]), "hellohi\n");
    let main = p.read("app/src/Main.nuni");
    p.write("app/src/Main.nuni", &main.replace("Hi.text\n", "Hi.text 1\n"));
    assert!(p.fails(&["check"]).contains("`Hi.text`"));
    assert!(p.ok(&["doc", "Hi"]).contains("text"));
    // One that only tests use is not there for the program.
    p.ok(&["remove", "me/hi"]);
    p.ok(&["add", "--dev", "../hi"]);
    p.write("app/nuni.toml", &p.read("app/nuni.toml").replace("\"../hi\"", renamed));
    p.write(
        "app/tests/HiTest.nuni",
        "module HiTest exposing (hi)\n\nimport Expect\nimport Hi\nimport Test exposing (test)\n\nhi = test \"hi\" (\\_ -> Expect.equal \"hi\" Hi.text)\n",
    );
    assert!(p.fails(&["run"]).contains("Hi"));
    let from_main = MAIN.replace("Hello", "Hi");
    p.write("app/src/Main.nuni", &from_main);
    let err = p.fails(&["test"]);
    assert!(err.contains("for tests and benchmarks only"), "{err}");
    p.write("app/src/Main.nuni", MAIN);
    assert_eq!(p.ok(&["run"]), "hello\n");
    p.ok(&["test"]);
    assert_eq!(p.ok(&["tree"]), "app\n  me/hello ../hello\n  me/hi ../hi, for tests\n");
}
