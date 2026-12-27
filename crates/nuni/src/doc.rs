//! `nuni doc`: what the modules of the project around here, its dependencies and the core library
//! say of themselves, in the terminal.

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use nuni_base::similar::{did_you_mean, similar};
use nuni_syntax::{Event, SyntaxKind as S, SyntaxTree, TokenKind as T};

use super::{Output, USAGE, default_threads, load_project, project_at};

/// What a module says.
struct Module {
    name: String,
    comment: String,
    items: Vec<Item>,
}

/// An exposed value or type.
struct Item {
    name: String,
    /// As it is written, without the value or the constructors nobody sees.
    declaration: String,
    comment: String,
}

pub(super) fn command(args: &[&str], o: &mut Output) -> Result<ExitCode, String> {
    let wanted = match args {
        [] => None,
        [name] if !name.starts_with('-') => Some(*name),
        _ => return Err(format!("doc: a module or a value, such as List.map\n{USAGE}")),
    };
    let modules = modules()?;
    let Some(wanted) = wanted else {
        let width = modules.iter().map(|m| m.name.len()).max().unwrap_or(0);
        for m in &modules {
            outln!(o, "{}", format!("{:width$}  {}", m.name, summary(&m.comment)).trim_end());
        }
        return Ok(ExitCode::SUCCESS);
    };
    if let Some(m) = modules.iter().find(|m| m.name == wanted) {
        out!(o, "{}", module(m));
        return Ok(ExitCode::SUCCESS);
    }
    let found: Vec<(&Module, &Item)> = modules
        .iter()
        .flat_map(|m| m.items.iter().map(move |i| (m, i)))
        .filter(|(m, i)| {
            i.name == wanted
                || wanted
                    .strip_suffix(&i.name)
                    .is_some_and(|q| q.strip_suffix('.') == Some(&m.name))
        })
        .collect();
    if found.is_empty() {
        let full =
            modules.iter().flat_map(|m| m.items.iter().map(|i| format!("{}.{}", m.name, i.name)));
        let short = modules.iter().flat_map(|m| m.items.iter().map(|i| i.name.clone()));
        let all: Vec<String> = match wanted.contains('.') {
            true => full.chain(modules.iter().map(|m| m.name.clone())).collect(),
            false => short.chain(modules.iter().map(|m| m.name.clone())).collect(),
        };
        let like = did_you_mean(&similar(wanted, all.iter().map(String::as_str)))
            .map(|s| format!(". {s}"));
        errln!(o, "doc: nothing here is named {wanted}{}", like.unwrap_or_default());
        return Ok(ExitCode::FAILURE);
    }
    for (n, (m, i)) in found.iter().enumerate() {
        if n > 0 {
            outln!(o, "");
        }
        outln!(o, "-- {}\n{}", m.name, i.declaration);
        if !i.comment.is_empty() {
            outln!(o, "\n{}", i.comment);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Every module that can be imported here, the project's own first.
fn modules() -> Result<Vec<Module>, String> {
    let dir = project_at(Path::new(".")).map_err(|e| e.to_string())?;
    let project = match dir.filter(|d| d.join(nuni_project::manifest::FILE).exists()) {
        Some(dir) => load_project(&dir, default_threads(), true)?.0,
        None => {
            let mut project = nuni_project::load_file(Vec::new());
            project.packages[0].modules.clear();
            // `test` and `bench` point here for what their modules are written with.
            let tests = project.packages.len();
            let core = project.packages[0].direct_deps[0];
            project.packages.push(nuni_project::test_library::package(Some(core)));
            project.packages[0].direct_deps.push(tests);
            project
        }
    };
    let mut all = Vec::new();
    let root = &project.packages[project.root];
    let library = |i: usize| nuni_driver::LIBRARIES.contains(&project.packages[i].name.as_str());
    // Whether a dependency's module hides the library's, as in an import.
    let hidden = |name: &str| {
        let mut others = root.direct_deps.iter().filter(|&&d| !library(d) && !root.test_deps.contains(&d));
        others.any(|&d| project.packages[d].exposed.iter().any(|e| root.name_of(d, e) == name))
    };
    for i in std::iter::once(project.root).chain(root.direct_deps.iter().copied()) {
        let package = &project.packages[i];
        let mut modules: Vec<Module> = package
            .modules
            .iter()
            .filter(|m| i == project.root || package.exposed.contains(&m.name))
            // One of the project's own is what an import of the name gives.
            .filter(|m| i == project.root || !root.modules.iter().any(|own| own.name == root.name_of(i, &m.name)))
            .filter(|m| !library(i) || !hidden(&m.name))
            .map(|m| {
                let mut module = read(root.name_of(i, &m.name), m.bytes.clone());
                if package.name == nuni_project::core_library::NAME {
                    module.items.iter_mut().for_each(opaque);
                }
                module
            })
            .collect();
        modules.sort_by(|a, b| a.name.cmp(&b.name));
        all.append(&mut modules);
    }
    Ok(all)
}

/// A type of the core library that stands for one of `Host`, which nobody can import, says only its name.
fn opaque(item: &mut Item) {
    let alias = item.declaration.strip_prefix("type alias ").and_then(|d| d.split_once('='));
    if let Some((name, of)) = alias
        && of.trim_start().starts_with("Host.")
    {
        item.declaration = format!("type {}", name.trim_end());
    }
}

/// The first sentence of a comment.
fn summary(comment: &str) -> &str {
    let first = comment.split("\n\n").next().unwrap_or("");
    let line = first.lines().next().unwrap_or("");
    match line.find(". ") {
        Some(end) => &line[..=end],
        None => line,
    }
}

/// `m`'s comment, each name that `@docs` lists with its declaration and what it says first.
fn module(m: &Module) -> String {
    let mut out = format!("module {}\n", m.name);
    let mut told: Vec<&str> = Vec::new();
    let tell = |out: &mut String, item: &Item| {
        for line in item.declaration.lines() {
            let _ = writeln!(out, "    {line}");
        }
        let summary = summary(&item.comment);
        if !summary.is_empty() {
            let _ = writeln!(out, "        {summary}");
        }
    };
    if !m.comment.is_empty() {
        out.push('\n');
    }
    for line in m.comment.lines() {
        let Some(names) = line.trim_start().strip_prefix("@docs ") else {
            let _ = writeln!(out, "{line}");
            continue;
        };
        for name in names.split(',').map(str::trim) {
            if let Some(item) = m.items.iter().find(|i| i.name == name.trim_matches(['(', ')'])) {
                told.push(&item.name);
                tell(&mut out, item);
            }
        }
    }
    let rest: Vec<&Item> = m.items.iter().filter(|i| !told.contains(&i.name.as_str())).collect();
    if !rest.is_empty() {
        out.push('\n');
    }
    rest.into_iter().for_each(|item| tell(&mut out, item));
    out
}

/// What the source of module `name` says.
fn read(name: &str, bytes: Vec<u8>) -> Module {
    let parsed = nuni_driver::parse_file(bytes);
    let (tree, source) = (&parsed.tree, parsed.source.bytes());
    let mut module = Module { name: name.to_owned(), comment: String::new(), items: Vec::new() };
    let mut exposed: Option<Vec<(String, bool)>> = None;
    let mut depth = 0;
    for event in tree.walk() {
        match event {
            Event::Enter(id) => {
                depth += 1;
                let node = tree.node(id);
                if depth != 2 {
                    continue;
                }
                let tokens = Tokens { tree, source, range: node.first_token..node.end_token };
                match node.kind {
                    S::ModuleHeader => {
                        module.comment = tokens.comment();
                        exposed = tokens.exposed();
                    }
                    S::ValueDecl
                    | S::TypeAlias
                    | S::CustomType
                    | S::ClassDecl => {
                        module.items.extend(tokens.item(node.kind, exposed.as_deref()));
                    }
                    _ => {}
                }
            }
            Event::Exit(_) => depth -= 1,
            Event::Token(_) => {}
        }
    }
    module
}

/// The tokens of a part of a file.
struct Tokens<'a> {
    tree: &'a SyntaxTree,
    source: &'a [u8],
    range: std::ops::Range<u32>,
}

impl Tokens<'_> {
    fn text(&self, from: u32, to: u32) -> String {
        let (start, end) = (self.tree.tokens.range(from).0, self.tree.tokens.range(to).1);
        String::from_utf8_lossy(&self.source[start as usize..end as usize]).into_owned()
    }

    fn significant(&self) -> impl DoubleEndedIterator<Item = u32> {
        let tree = self.tree;
        self.range.clone().filter(move |&t| !tree.token_kind(t).is_trivia())
    }

    /// The text of the documentation comment among them.
    fn comment(&self) -> String {
        let at = self.range.clone().find(|&t| self.tree.token_kind(t) == T::DocComment);
        let Some(at) = at else { return String::new() };
        let text = self.text(at, at);
        text.trim_start_matches("{-|").trim_end_matches("-}").trim().to_owned()
    }

    /// What a header exposes, each with whether it is `(..)` too; `None` for all of it.
    fn exposed(&self) -> Option<Vec<(String, bool)>> {
        let tokens: Vec<u32> = self.significant().collect();
        let from = tokens.iter().position(|&t| self.tree.token_kind(t) == T::KwExposing)?;
        let texts: Vec<String> = tokens[from + 2..].iter().map(|&t| self.text(t, t)).collect();
        let mut names: Vec<(String, bool)> = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            let kind = self.tree.token_kind(tokens[from + 2 + i]);
            if matches!(kind, T::LowerName | T::UpperName) {
                names.push((text.clone(), false));
            } else if text.starts_with('.') {
                names.last_mut()?.1 = true;
            }
        }
        Some(names)
    }

    fn item(&self, kind: S, exposed: Option<&[(String, bool)]>) -> Option<Item> {
        let tokens: Vec<u32> =
            self.significant().filter(|&t| self.tree.token_kind(t) != T::DocComment).collect();
        let is = |t: u32, kind: T| self.tree.token_kind(t) == kind;
        let named = |t: &&u32| is(**t, T::LowerName) || is(**t, T::UpperName);
        let equals = tokens.iter().position(|&t| is(t, T::Equals)).unwrap_or(tokens.len());
        let (name, end) = match kind {
            S::ValueDecl => {
                let name = self.text(tokens[0], tokens[0]);
                // `name : type` and then `name … =`; or the definition alone.
                let again = tokens.get(1).filter(|&&t| is(t, T::Colon)).and_then(|_| {
                    (2..tokens.len()).find(|&i| {
                        self.text(tokens[i], tokens[i]) == name && self.starts_line(tokens[i])
                    })
                });
                (name, again.unwrap_or(1))
            }
            // `class [context =>] Name a where`: the name is before the variable.
            S::ClassDecl => {
                let at = tokens.iter().position(|&t| is(t, T::KwWhere)).unwrap_or(tokens.len());
                (self.text(tokens[at - 2], tokens[at - 2]), at)
            }
            // `type alias Name`, `type Name`: the keywords are names to no one else.
            _ => {
                let name = tokens.iter().skip(1).filter(|t| named(t));
                let name = name.map(|&t| self.text(t, t)).find(|n| n != "alias")?;
                (name, tokens.len())
            }
        };
        let open = match exposed {
            None => true,
            Some(names) => names.iter().find(|(n, _)| *n == name)?.1,
        };
        let end = match kind {
            S::CustomType if !open => equals,
            // An instance needs the methods, whether or not others can be called.
            S::ClassDecl => tokens.len(),
            _ => end,
        };
        Some(Item {
            name,
            declaration: self.text(tokens[0], tokens[end - 1]),
            comment: self.comment(),
        })
    }

    /// Whether token `t` is at the start of a line.
    fn starts_line(&self, t: u32) -> bool {
        let at = self.tree.tokens.range(t).0 as usize;
        at == 0 || self.source[at - 1] == b'\n'
    }
}
