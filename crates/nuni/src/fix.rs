//! `nuni check --fix`: makes the changes that problems offer, where there is one to make.

use nuni_base::{DiagKind, Diagnostic, FileId};
use nuni_driver::{ModuleOutcome, Options, Project, ProjectResult, check};

/// How often it checks again: a change can bring another problem to light.
const ROUNDS: usize = 20;

/// What was changed.
#[derive(Default)]
pub(super) struct Fixed {
    /// How many errors are gone.
    pub(super) errors: usize,
    /// How many imports were removed, or a part of them.
    pub(super) imports: usize,
}

/// Changes `project`, whose root package's modules are in `paths` and give `result`, and then the
/// files. A change that leaves its module with as many problems as before is not made. What is not used
/// is removed from a module without errors. Returns what is found of what is left, and what was changed.
pub(super) fn apply(
    project: &mut Project,
    paths: &[String],
    mut result: ProjectResult,
    options: &Options,
) -> Result<(ProjectResult, Fixed), String> {
    let before = project.packages[project.root].modules.clone();
    let mut fixed = Fixed::default();
    // The modules whose changes did not help.
    let mut given_up: Vec<usize> = Vec::new();
    for _ in 0..ROUNDS {
        let mut changed = Vec::new();
        for i in 0..before.len() {
            let module = &mut project.packages[project.root].modules[i];
            let Some(m) = (result.modules.iter()).find(|m| {
                m.package == project.root && m.name == module.name && m.shadowed_by.is_none()
            }) else {
                continue;
            };
            if given_up.contains(&i) || module.bytes != m.source.bytes() {
                continue;
            }
            let text = edited(&module.bytes, m.file, if m.diagnostics.is_empty() { &m.warnings } else { &m.diagnostics });
            if let Some(text) = text {
                changed.push((
                    i,
                    std::mem::replace(&mut module.bytes, text),
                    problems(m),
                ));
            }
        }
        if changed.is_empty() {
            break;
        }
        let after = check(project, options);
        for (i, text, had) in changed {
            let module = &mut project.packages[project.root].modules[i];
            let m =
                after.modules.iter().find(|m| m.package == project.root && m.name == module.name);
            let has = m.map_or((usize::MAX, 0), problems);
            if has < had {
                fixed.errors += had.0 - has.0;
                fixed.imports += if had.0 == 0 { had.1 - has.1 } else { 0 };
            } else {
                module.bytes = text;
                given_up.push(i);
            }
        }
        result = check(project, options);
    }
    let modules = &project.packages[project.root].modules;
    for ((module, before), path) in modules.iter().zip(&before).zip(paths) {
        if module.bytes != before.bytes {
            std::fs::write(path, &module.bytes).map_err(|e| format!("{path}: {e}"))?;
        }
    }
    Ok((result, fixed))
}

/// How many errors a module has, and how many warnings.
fn problems(m: &ModuleOutcome) -> (usize, usize) {
    (m.diagnostics.iter().filter(|d| d.kind != DiagKind::Note).count(), m.warnings.len())
}

/// `text` with the only fix of each problem that has just one, or `None` if there are none.
fn edited(text: &[u8], file: FileId, diagnostics: &[Diagnostic]) -> Option<Vec<u8>> {
    let mut edits: Vec<(usize, usize, &str)> = Vec::new();
    for d in diagnostics {
        let [fix] = d.fixes.as_slice() else { continue };
        let new =
            || fix.edits.iter().map(|(at, new)| (at.start as usize, at.end as usize, new.as_str()));
        let clash =
            |(a, b, _): (usize, usize, &str)| edits.iter().any(|e| a < e.1 && e.0 < b || a == e.0);
        if fix.edits.iter().all(|(at, _)| at.file == file) && !new().any(clash) {
            edits.extend(new());
        }
    }
    if edits.is_empty() {
        return None;
    }
    edits.sort();
    let (mut out, mut from) = (Vec::with_capacity(text.len()), 0);
    for (start, end, new) in edits {
        out.extend_from_slice(&text[from..start]);
        out.extend_from_slice(new.as_bytes());
        from = end;
    }
    out.extend_from_slice(&text[from..]);
    Some(out)
}
