//! Packages in directories and in repositories: which state of each a project gets, what the lock
//! holds, and what cannot be.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use nuni_driver::Origin;
use nuni_project::git::{self, Store};
use nuni_project::resolve::{self, Resolved};
use nuni_project::{Loaded, Manifest, Version, load, lock};

/// A directory of the test's own.
struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Place {
    fn new(name: &str) -> Place {
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Place(dir)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Package `me/NAME` in the directory NAME, which exposes `Name`, with these dependencies.
    fn package(&self, name: &str, deps: &str) {
        let module = name[..1].to_uppercase() + &name[1..];
        self.write(
            &format!("{name}/nuni.toml"),
            &format!("[project]\nname = \"me/{name}\"\nexposed = [\"{module}\"]\n\n[dependencies]\n{deps}"),
        );
        self.write(
            &format!("{name}/src/{module}.nuni"),
            &format!("module {module} exposing (x)\n\nx = 1\n"),
        );
    }

    fn git(&self, name: &str, args: &[&str]) -> String {
        let dir = self.0.join(name);
        let set = [
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
        ];
        let out = Command::new("git").arg("-C").arg(dir).args(set).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// What [`Place::package`] writes, as version `version` of the repository NAME.
    fn publish(&self, name: &str, version: &str, deps: &str) -> String {
        self.package(name, deps);
        if !self.0.join(name).join(".git").exists() {
            self.git(name, &["init", "-q"]);
        }
        self.write(&format!("{name}/VERSION"), version);
        self.git(name, &["add", "-A"]);
        self.git(name, &["commit", "-qm", version]);
        self.git(name, &["tag", version]);
        self.git(name, &["rev-parse", "HEAD"])
    }

    /// A dependency on version `version` of NAME.
    fn at(&self, name: &str, version: &str) -> String {
        format!("\"me/{name}\" = {{ git = \"{}\", version = \"{version}\" }}\n", self.url(name))
    }

    fn url(&self, name: &str) -> String {
        format!("file://{}", self.0.join(name).display())
    }

    fn app(&self, deps: &str) -> PathBuf {
        self.write(
            "app/nuni.toml",
            &format!("[project]\nname = \"app\"\n\n[dependencies]\n{deps}"),
        );
        self.write("app/src/Main.nuni", "module Main exposing (main)\n\nmain = \"\"\n");
        self.0.join("app")
    }

    fn store(&self) -> Store {
        Store { root: self.0.join("store"), online: true, tell: false }
    }

    /// What `app` needs, with its lock written.
    fn update(&self) -> Result<Resolved, String> {
        let dir = self.0.join("app");
        let project = Manifest::read(&dir).map_err(|e| e.0)?;
        let (found, lock) = resolve::fresh(&dir, &project, &self.store()).map_err(|e| e.0)?;
        fs::write(dir.join(lock::FILE), lock::text(&lock)).unwrap();
        Ok(found)
    }

    fn load(&self, tests: bool) -> Result<Loaded, String> {
        load(&self.0.join("app"), &self.store(), 2, tests).map_err(|e| e.0)
    }
}

/// The packages found and their versions.
fn states(found: &Resolved) -> Vec<String> {
    let mut all: Vec<String> = (found.packages.iter())
        .map(|p| match &p.locked {
            Some(l) => format!("{} {}", p.name, l.wanted),
            None => p.name.clone(),
        })
        .collect();
    all.sort();
    all
}

#[test]
fn the_highest_version_asked_for_is_taken() {
    let p = Place::new("highest");
    p.publish("data", "1.0.0", "");
    p.publish("data", "1.2.0", "");
    p.publish("data", "1.4.0", "");
    p.publish("left", "1.0.0", &p.at("data", "1.2.0"));
    p.app(&(p.at("data", "1.0.0") + &p.at("left", "1.0.0")));
    let found = p.update().unwrap();
    // 1.4.0 is there, but nobody asks for it.
    assert_eq!(states(&found), ["me/data 1.2.0", "me/left 1.0.0"]);
    let loaded = p.load(false).unwrap();
    let names: Vec<&str> = loaded.project.packages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["app", "elm/core", "me/data", "me/left"]);
    assert!(loaded.project.packages[2..].iter().all(|p| p.origin == Origin::Fetched));
    assert_eq!(loaded.project.packages[3].direct_deps, [2, 1]);
    // What an older version needs and the one that is taken does not, is not there.
    p.publish("old", "1.0.0", "");
    p.publish("mid", "1.0.0", &p.at("old", "1.0.0"));
    p.publish("mid", "1.1.0", "");
    p.publish("left", "1.1.0", &p.at("mid", "1.1.0"));
    p.app(&(p.at("mid", "1.0.0") + &p.at("left", "1.1.0")));
    assert_eq!(states(&p.update().unwrap()), ["me/left 1.1.0", "me/mid 1.1.0"]);
}

#[test]
fn what_older_versions_ask_for_is_no_problem() {
    let p = Place::new("older");
    p.publish("left", "1.0.0", &p.at("mid", "1.1.0"));
    p.publish("base", "1.0.0", "");
    p.publish("base", "2.0.0", "");
    p.publish("mid", "1.0.0", &(p.at("left", "1.0.0") + &p.at("base", "2.0.0")));
    p.publish("mid", "1.1.0", &p.at("base", "1.0.0"));
    // `mid` 1.0.0 needs `left` in a circle, and another major version of `base`.
    p.app(&(p.at("mid", "1.0.0") + &p.at("base", "1.0.0") + &p.at("left", "1.0.0")));
    assert_eq!(states(&p.update().unwrap()), ["me/base 1.0.0", "me/left 1.0.0", "me/mid 1.1.0"]);
    // A version nobody gets need not be there, whoever asks first.
    p.publish("base", "1.1.0", "");
    p.git("base", &["tag", "-d", "1.0.0"]);
    p.package("lower", &p.at("base", "1.0.0"));
    p.package("upper", &p.at("base", "1.1.0"));
    let path = |name: &str| format!("\"me/{name}\" = {{ path = \"../{name}\" }}\n");
    for (a, b) in [("lower", "upper"), ("upper", "lower")] {
        let app = p.app(&(path(a) + &path(b)));
        let _ = fs::remove_file(app.join(lock::FILE));
        assert_eq!(states(&p.update().unwrap()), ["me/base 1.1.0", "me/lower", "me/upper"]);
    }
    // This project among them.
    p.package("round", "\"me/app\" = { path = \"../app\" }\n");
    let app = p.app(&path("round"));
    let manifest = fs::read_to_string(app.join("nuni.toml")).unwrap();
    fs::write(app.join("nuni.toml"), manifest.replace("\"app\"", "\"me/app\"")).unwrap();
    assert!(p.load(false).unwrap_err().contains("which is this project"));
}

#[test]
fn a_program_has_one_of_each() {
    let p = Place::new("one");
    p.publish("data", "1.0.0", "");
    let rev = p.publish("data", "2.0.0", "");
    p.publish("left", "1.0.0", &p.at("data", "2.0.0"));
    p.app(&(p.at("data", "1.0.0") + &p.at("left", "1.0.0")));
    let e = p.update().unwrap_err();
    assert!(e.contains("different major versions"), "{e}");
    assert!(e.contains("app wants 1.0.0") && e.contains("me/left wants 2.0.0"), "{e}");
    // What the project takes at a commit or from a directory is everybody's.
    let pinned = format!("\"me/data\" = {{ git = \"{}\", rev = \"{rev}\" }}\n", p.url("data"));
    p.app(&(pinned + &p.at("left", "1.0.0")));
    let found = p.update().unwrap();
    assert_eq!(states(&found), [format!("me/data {}", &rev[..12]), "me/left 1.0.0".into()]);
    p.app(&("\"me/data\" = { path = \"../data\" }\n".to_owned() + &p.at("left", "1.0.0")));
    assert_eq!(states(&p.update().unwrap()), ["me/data", "me/left 1.0.0"]);
    // The same package of two places.
    p.package("path", &p.at("data", "1.0.0"));
    let elsewhere = p.at("data", "1.0.0").replace("/data\", v", "/data/.git\", v");
    p.app(&("\"me/path\" = { path = \"../path\" }\n".to_owned() + &elsewhere));
    let e = p.update().unwrap_err();
    assert!(e.contains("two places"), "{e}");
}

#[test]
fn the_lock_says_what_is_used() {
    let p = Place::new("lock");
    let rev = p.publish("data", "1.0.0", "");
    let app = p.app(&p.at("data", "1.0.0"));
    let e = p.load(false).unwrap_err();
    assert!(e.contains("does not have me/data 1.0.0") && e.contains("nuni update --lock"), "{e}");
    p.update().unwrap();
    let written = fs::read_to_string(app.join(lock::FILE)).unwrap();
    assert!(
        written.contains(&format!("version = \"1.0.0\", rev = \"{rev}\", sha256 = \"")),
        "{written}"
    );
    // A tag that moves later changes nothing here.
    p.write("data/src/Data.nuni", "module Data exposing (x)\n\nx = 2\n");
    p.git("data", &["commit", "-qam", "again"]);
    p.git("data", &["tag", "-f", "1.0.0"]);
    fs::remove_dir_all(p.0.join("store")).unwrap();
    let source =
        |l: Loaded| String::from_utf8(l.project.packages[2].modules[0].bytes.clone()).unwrap();
    assert!(source(p.load(false).unwrap()).contains("x = 1"));
    p.update().unwrap();
    assert_eq!(fs::read_to_string(app.join(lock::FILE)).unwrap(), written);
    // Other content for a commit is refused.
    fs::remove_dir_all(p.0.join("store")).unwrap();
    let hash = written.split("sha256 = \"").nth(1).unwrap()[..64].to_owned();
    fs::write(app.join(lock::FILE), written.replace(&hash, &"0".repeat(64))).unwrap();
    let e = p.load(false).unwrap_err();
    assert!(e.contains("is not what nuni.lock says"), "{e}");
    // One that nothing needs, and a lower version than is there.
    fs::write(app.join(lock::FILE), &written).unwrap();
    p.app("");
    assert!(p.load(false).unwrap_err().contains("nothing needs me/data"));
    p.publish("data", "1.1.0", "");
    p.app(&p.at("data", "1.1.0"));
    p.update().unwrap();
    p.app(&p.at("data", "1.0.0"));
    assert!(p.load(false).is_err());
    // Without the network what is here is enough.
    p.update().unwrap();
    let offline = Store { online: false, ..p.store() };
    assert!(load(&app, &offline, 1, false).is_ok());
    fs::remove_dir_all(p.0.join("store")).unwrap();
    assert!(load(&app, &offline, 1, false).unwrap_err().0.contains("not on this machine"));
}

#[test]
fn versions_are_tags() {
    let p = Place::new("tags");
    let first = p.publish("data", "1.0.0", "");
    p.git("data", &["tag", "nightly"]);
    p.git("data", &["tag", "1.0"]);
    p.write("data/VERSION", "x");
    p.git("data", &["commit", "-qam", "x"]);
    p.git("data", &["tag", "-am", "with a text", "v1.10.0"]);
    let head = p.git("data", &["rev-parse", "HEAD"]);
    p.git("data", &["tag", "1.9.0", &first]);
    let found = git::versions(&p.url("data")).unwrap();
    let found: Vec<_> =
        found.iter().map(|(v, tag, rev)| (v.to_string(), tag.as_str(), rev.as_str())).collect();
    assert_eq!(
        found,
        [
            ("1.0.0".to_owned(), "1.0.0", first.as_str()),
            ("1.9.0".into(), "1.9.0", &first),
            ("1.10.0".into(), "v1.10.0", &head)
        ]
    );
    assert_eq!(git::head(&p.url("data")).unwrap(), head);
    p.app(&p.at("data", "1.10.0"));
    p.update().unwrap();
    assert!(p.load(false).is_ok());
    assert!(git::versions(&p.url("nothing")).is_err());
    assert!(Version(1, 10, 0) > Version(1, 9, 9));
}

#[test]
fn directories_and_names() {
    let p = Place::new("names");
    p.package("csv", "");
    p.package("other", "\"me/csv\" = { path = \"../csv\" }\n");
    let both = "\"me/csv\" = { path = \"../csv\" }\n\"me/other\" = { path = \"../other\" }\n";
    p.app(both);
    let loaded = p.load(false).unwrap();
    assert_eq!(loaded.project.packages.len(), 4);
    assert!(loaded.files[2][0].ends_with("csv/src/Csv.nuni") && loaded.files[1].is_empty());
    // Two packages with one name for a module.
    p.write("other/nuni.toml", "[project]\nname = \"me/other\"\nexposed = [\"Csv\"]\n");
    p.write("other/src/Csv.nuni", "module Csv exposing (y)\n\ny = 1\n");
    let e = p.load(false).unwrap_err();
    assert!(e.contains("both me/csv and me/other have a module Csv"), "{e}");
    assert!(e.contains("\"me/other\" = { …, modules = { Csv = \"OtherCsv\" } }"), "{e}");
    let renamed = both.replace("../other\"", "../other\", modules = { Csv = \"OtherCsv\" }");
    let app = p.app(&renamed);
    let packages = p.load(false).unwrap().project.packages;
    assert_eq!(packages[0].name_of(3, "Csv"), "OtherCsv");
    assert_eq!(packages[0].name_of(2, "Csv"), "Csv");
    p.app(&both.replace("../other\"", "../other\", modules = { Cvs = \"OtherCsv\" }"));
    assert!(p.load(false).unwrap_err().contains("me/other exposes no Cvs"));
    // One of the project's own.
    p.app(&renamed);
    p.write("app/src/Csv.nuni", "module Csv exposing (y)\n\ny = 1\n");
    assert!(p.load(false).unwrap_err().contains("me/csv has a module Csv as this project does"));
    fs::remove_file(app.join("src/Csv.nuni")).unwrap();
    // One of the core library's.
    p.write("other/nuni.toml", "[project]\nname = \"me/other\"\nexposed = [\"List\"]\n");
    p.write("other/src/List.nuni", "module List exposing (y)\n\ny = 1\n");
    p.app(both);
    let e = p.load(false).unwrap_err();
    assert!(e.contains("\"me/other\" = { …, modules = { List = \"OtherList\" } }"), "{e}");
}

#[test]
fn what_cannot_be() {
    let p = Place::new("cannot");
    p.package("a", "\"me/b\" = { path = \"../b\" }\n");
    p.package("b", "\"me/a\" = { path = \"../a\" }\n");
    p.app("\"me/a\" = { path = \"../a\" }\n");
    assert!(p.load(false).unwrap_err().contains("need each other"));
    p.app("\"you/a\" = { path = \"../a\" }\n");
    assert!(
        p.load(false).unwrap_err().contains("is the package me/a, and it is asked for as you/a")
    );
    p.app("\"me/a\" = { path = \"../nothing\" }\n");
    assert!(p.load(false).unwrap_err().contains("me/a should be in"));
    // A repository that needs a directory beside it.
    p.package("b", "");
    p.publish("a", "1.0.0", "\"me/b\" = { path = \"../b\" }\n");
    p.app(&p.at("a", "1.0.0"));
    assert!(p.update().unwrap_err().contains("which nobody else has"));
    p.app(&p.at("a", "3.0.0"));
    assert!(p.update().unwrap_err().contains("me/a has no version 3.0.0"));
    // An Elm project says what to do.
    let app = p.app("");
    fs::rename(app.join("nuni.toml"), app.join("elm.json")).unwrap();
    assert!(p.load(false).unwrap_err().contains("is an Elm project"));
}

#[test]
fn tests_have_dependencies_of_their_own() {
    let p = Place::new("dev");
    p.package("fixtures", "\"me/inner\" = { path = \"../inner\" }\n");
    p.package("inner", "");
    let app = p.app("");
    fs::write(
        app.join("nuni.toml"),
        "[project]\nname = \"app\"\n\n[dev-dependencies]\n\"me/fixtures\" = { path = \"../fixtures\" }\n",
    )
    .unwrap();
    p.write("app/tests/ATest.nuni", "module ATest exposing (x)\n\nx = 1\n");
    p.write("app/benchmarks/ABench.nuni", "module ABench exposing (x)\n\nx = 1\n");
    let names = |tests| {
        let loaded = p.load(tests).unwrap().project;
        let packages: Vec<String> = loaded.packages.iter().map(|p| p.name.clone()).collect();
        (loaded.packages[0].modules.len(), packages)
    };
    let of = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
    assert_eq!(names(false), (1, of(&["app", "elm/core"])));
    let all = of(&["app", "elm/core", "me/fixtures", "me/inner", "elm-explorations/test"]);
    assert_eq!(names(true), (3, all));
    p.write("app/tests/Main.nuni", "module Main exposing (x)\n\nx = 1\n");
    assert!(p.load(true).unwrap_err().contains("are both the module Main"));
}
