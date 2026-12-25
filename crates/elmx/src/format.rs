//! File selection, diagnostics and in-place edits for elmx format.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use elmx::report::{self, Format, Source};
use elmx_base::{FileId, LineIndex};
use elmx_elm_project::{ElmJson, parse_elm_json};
use elmx_syntax::{ParseOptions, SourceText, SyntaxTree, lex, parse};

use super::{Output, directory};

pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let mut check = false;
    let mut paths = Vec::new();
    for &arg in args {
        match arg {
            "--check" if !check => check = true,
            "--check" => return Err("format: --check given twice".into()),
            "-" => paths.push(PathBuf::from("-")),
            _ if arg.starts_with('-') => return Err(format!("format: unknown option {arg:?}")),
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    if paths.len() > 1 && paths.iter().any(|p| p == Path::new("-")) {
        return Err("format: use - without file names".into());
    }
    let mut files = Vec::new();
    if paths.is_empty() {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let dir = root(&cwd).ok_or("format: no elm.json here, give files or -")?;
        paths.extend(manifest(dir)?.source_dirs.iter().map(|d| dir.join(d)));
        if dir.join("tests").is_dir() {
            paths.push(dir.join("tests"));
        }
        for path in paths {
            walk(&path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        for file in &mut files {
            if let Ok(relative) = file.strip_prefix(&cwd) {
                *file = relative.to_path_buf();
            }
        }
    } else {
        for path in paths {
            if path != Path::new("-") && path.is_dir() {
                walk(&path, &mut files).map_err(|e| format!("{}: {e}", path.display()))?;
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files.dedup();
    elmx_base::on_big_stack(|| {
        let mut ok = true;
        for path in files {
            ok &= one(&path, check, o)?;
        }
        Ok(if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE })
    })
}

fn root(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|d| d.join("elm.json").is_file())
}

fn manifest(dir: &Path) -> Result<ElmJson, String> {
    let path = dir.join("elm.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_elm_json(&text).map_err(|e| e.to_string())
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(&path, files)?;
        } else if path.extension().is_some_and(|e| e == "elm") && path.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

fn read(text: &SourceText, options: ParseOptions) -> SyntaxTree {
    let file = FileId(0);
    parse(lex(text, file), file, options).0
}

fn one(path: &Path, check: bool, o: &mut Output) -> Result<bool, String> {
    let stdin = path == Path::new("-");
    let label = path.display();
    let input = if stdin {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).map_err(|e| format!("stdin: {e}"))?;
        bytes
    } else {
        fs::read(path).map_err(|e| format!("{label}: {e}"))?
    };
    let dir = directory(path).canonicalize().map_err(|e| format!("{label}: {e}"))?;
    let package = root(&dir).and_then(|d| manifest(d).ok()).and_then(|m| m.name);
    let options = elmx_driver::parse_options(package.as_deref().unwrap_or("app"));
    let text = SourceText::new(input).map_err(|e| format!("{label}: {e}"))?;
    let tree = read(&text, options);
    let src = text.bytes();
    if !tree.diagnostics.is_empty() {
        let index = LineIndex::new(src, &tree.tokens.cr_ranges);
        let name = if stdin { "<stdin>".into() } else { label.to_string() };
        let source = Source { path: &name, text: src, index: &index };
        for d in &tree.diagnostics {
            err!(o, "{}", report::render(d, source, Format::Human, report::colors()));
        }
        return Ok(false);
    }
    let after = formatted(path, &tree, src, options)?;
    let changed = after.bytes() != src;
    if check {
        if changed {
            outln!(o, "{label}");
        }
        return Ok(!changed);
    }
    if stdin {
        if let Err(e) = std::io::stdout().lock().write_all(after.bytes())
            && e.kind() != std::io::ErrorKind::BrokenPipe
        {
            return Err(format!("stdout: {e}"));
        }
    } else if changed {
        replace(path, after.bytes()).map_err(|e| format!("{label}: {e}"))?;
    }
    Ok(true)
}

pub(super) fn replacement(path: &Path, input: &str) -> Option<String> {
    let package = root(directory(path)).and_then(|d| manifest(d).ok()).and_then(|m| m.name);
    let options = elmx_driver::parse_options(package.as_deref().unwrap_or("app"));
    let text = SourceText::new(input.as_bytes().to_vec()).ok()?;
    let tree = read(&text, options);
    if !tree.diagnostics.is_empty() {
        return None;
    }
    let after = formatted(path, &tree, text.bytes(), options).ok()?;
    (after.bytes() != text.bytes()).then(|| String::from_utf8_lossy(after.bytes()).into_owned())
}

fn formatted(
    path: &Path,
    tree: &SyntaxTree,
    src: &[u8],
    options: ParseOptions,
) -> Result<SourceText, String> {
    let label = path.display();
    let formatted = elmx_format::format(tree, src);
    let changed = formatted != src;
    let after = SourceText::new(formatted).map_err(|e| format!("{label}: {e}"))?;
    if changed {
        let again = read(&after, options);
        if !again.diagnostics.is_empty()
            || !elmx_format::equivalent(tree, src, &again, after.bytes())
        {
            return Err(format!(
                "{label}: internal error: formatting changed the syntax tree, a token or a comment"
            ));
        }
    }
    Ok(after)
}

/// Follow source links and publish a complete file with the original permissions.
fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let path = path.canonicalize()?;
    let file = fs::OpenOptions::new().write(true).open(&path)?;
    let permissions = file.metadata()?.permissions();
    let tmp = directory(&path).join(format!(".format.{}", std::process::id()));
    let mut output = fs::File::create_new(&tmp)?;
    let result = output
        .write_all(bytes)
        .and_then(|()| output.set_permissions(permissions))
        .and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
