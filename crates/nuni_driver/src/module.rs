//! One module's record and its phase 1: the record each phase fills in turn (phase 1 its tree
//! and what the tree says, phase 2 what the project says about it, phase 3 reads it), and the
//! parse that starts it (source, tree, header checks, written imports).

use std::sync::OnceLock;

use nuni_base::{
    DiagKind, Diagnostic, FileId, Interner, LineIndex, LocalInterner, ModuleId, Phase, Span, codes,
};
use nuni_syntax::ast;
use nuni_syntax::{SourceText, SyntaxTree};

use crate::imports::{Component, Import, Target};
use crate::{DEPENDENCY_CEILING, ModuleSource, Origin, Project, Verdict, decide, parse_options};

/// One module, from its parse to its verdict: phase 1 fills its tree and what the tree says,
/// phase 2 what the project says about it, and phase 3 reads it. Its file-local name table is
/// not in it but beside it (the crawl's `locals`): that table borrows the sources, which move
/// into the records once the merge has consumed it, so a record has no lifetime.
pub(crate) struct Module {
    // Phase 1.
    pub(crate) package: usize,
    /// Its index in the sorted order of every module of the project.
    pub(crate) file: FileId,
    pub(crate) name: String,
    /// The span of the name in its header, if it has one.
    pub(crate) header: Option<Span>,
    pub(crate) tree: SyntaxTree,
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// Its imports as written (the default ones first), to resolve.
    pub(crate) written: Vec<Import>,
    /// No syntax errors.
    pub(crate) ok: bool,
    /// Its header and imports parsed (`SyntaxTree::analyzable`): with syntax errors elsewhere,
    /// its imports are resolved and its other declarations analyzed (plan M5, recovery).
    pub(crate) analyzable: bool,
    /// Its parse panicked: decided `Internal`, its imports not followed.
    pub(crate) panicked: bool,
    /// Its line index, made in the parse job (a scan of its bytes, parallel there).
    pub(crate) line_index: LineIndex,
    /// The dependency package exposing a module of this name, which Elm reads instead.
    pub(crate) shadowed_by: Option<usize>,
    /// Its default imports.
    pub(crate) defaults: &'static [nuni_canon::ImportSpec],
    /// Whether its package is a kernel package.
    pub(crate) kernel: bool,
    /// A dependency's module: Elm built its package, so its own Types errors do not decide its
    /// verdict (they are nuni's to explain: a nuni bug, or an Elm accident Elm accepts and the
    /// ledger records). They stay among its diagnostics.
    pub(crate) trusted: bool,
    /// Whether it may use `Debug`.
    pub(crate) debug: bool,

    // Phase 2.
    /// Set by the merge, which interns it.
    pub(crate) canonical: Option<nuni_ir::ModuleName>,
    /// The modules of other packages that have another name in this one's, with that name.
    pub(crate) renamed: Vec<(nuni_ir::ModuleName, nuni_base::Symbol)>,
    /// Its own after the merge; until then (and for a module whose parse panicked) the empty
    /// source an empty tree is lexed from (I1, I3: a tree and its source agree).
    pub(crate) source: SourceText,
    /// Its resolved imports, without repeats.
    pub(crate) imports: Vec<ModuleId>,
    /// Per import, in order (the default ones first): the module, or `None` for a kernel
    /// module or a failed import.
    pub(crate) targets: Vec<Option<ModuleId>>,
    /// The last phase its analysis runs.
    pub(crate) through: Phase,
    /// What its own facts decide ([`decide::decide`]).
    pub(crate) decision: decide::Decision,
    /// Read only through syntax-broken modules: Elm never reads it (`ModuleOutcome::hidden`).
    pub(crate) hidden: bool,
}

impl Module {
    /// Module `name` of package `p` with its tree and line index, before anything else is
    /// known of it.
    pub(crate) fn new(
        project: &Project,
        p: usize,
        file: FileId,
        name: String,
        tree: SyntaxTree,
        line_index: LineIndex,
    ) -> Module {
        let package = &project.packages[p];
        Module {
            package: p,
            file,
            name,
            header: None,
            line_index,
            tree,
            diagnostics: Vec::new(),
            written: Vec::new(),
            ok: true,
            analyzable: false,
            panicked: false,
            shadowed_by: None,
            defaults: defaults_of(project, p),
            kernel: parse_options(&package.name).kernel,
            trusted: p != project.root && package.origin == Origin::Library,
            debug: p == project.root || package.origin != Origin::Fetched,
            canonical: None,
            renamed: Vec::new(),
            source: SourceText::new(Vec::new()).expect("an empty source"),
            imports: Vec::new(),
            targets: Vec::new(),
            through: Phase::Syntax,
            decision: decide::Decision::Waits,
            hidden: false,
        }
    }

    /// Module `name` of package `p`, read as `file`, whose parse panicked with `message`: an
    /// `Internal` diagnostic and the tree of `empty` (I1, I3: a tree and its source agree),
    /// its imports not followed.
    pub(crate) fn panicked<'s>(
        project: &Project,
        p: usize,
        file: FileId,
        name: String,
        empty: &'s SourceText,
        message: &str,
    ) -> (Module, LocalInterner<'s>) {
        let opts = parse_options(&project.packages[p].name);
        let (tree, local, line_index) = parse_source(empty, file, opts);
        let mut module = Module::new(project, p, file, name, tree, line_index);
        module.diagnostics = vec![Diagnostic::internal(
            Phase::Syntax,
            Span::new(file, 0, 0),
            format!("internal error: {message}"),
        )];
        module.panicked = true;
        (module, local)
    }

    pub(crate) fn canonical(&self) -> nuni_ir::ModuleName {
        self.canonical.expect("the merge names every module read")
    }

    /// Phase 2 for this module, once its names are merged into `interner`: its canonical name,
    /// its resolved imports (`targets`, each module by its index in the sorted order, `id`
    /// giving its `ModuleId`; `None` for one the check did not read), the phase it runs
    /// through (`through`, capped for a dependency), and its decision; a cycle member's
    /// decision gets its note here, from `cycle`: its own import cycle, with every slot's
    /// ([`crate::imports::components`]), which tell the imports that lead into it.
    pub(crate) fn settle(
        &mut self,
        project: &Project,
        interner: &mut Interner,
        through: Phase,
        targets: &[Target],
        id: impl Fn(usize) -> Option<ModuleId>,
        cycle: Option<(Component, &[Option<Component>])>,
    ) {
        let mut named = |package: usize, module: &str| {
            let name = &project.packages[package].name;
            let (author, proj) = name.split_once('/').unwrap_or(("author", "project"));
            nuni_ir::ModuleName {
                author: interner.intern(author),
                project: interner.intern(proj),
                module: interner.intern(module),
            }
        };
        self.canonical = Some(named(self.package, &self.name));
        let renames = &project.packages[self.package].renames;
        let renames: Vec<_> =
            renames.iter().map(|r| (named(r.package, &r.theirs), &r.ours)).collect();
        self.renamed = renames.into_iter().map(|(m, ours)| (m, interner.intern(ours))).collect();
        for t in targets {
            let id = t.module().and_then(&id);
            if let Some(id) = id
                && !self.imports.contains(&id)
            {
                self.imports.push(id);
            }
            self.targets.push(id);
        }
        self.through = if self.trusted { through.min(DEPENDENCY_CEILING) } else { through };
        // Through Syntax, the import graph decides nothing: no Imports diagnostics, cycles or
        // import errors (and, in the scheduler, no blocking).
        if self.through < Phase::Imports {
            self.diagnostics.retain(|d| d.phase != Phase::Imports);
        }
        // Elm never reads a shadowed module (`Build.hs:276-278`): blocked, whatever it holds.
        if self.shadowed_by.is_some() {
            self.diagnostics.clear();
        }
        self.decision = decide::decide(&decide::Facts {
            panicked: self.panicked,
            shadowed: self.shadowed_by.is_some(),
            ok: self.ok,
            analyzable: self.analyzable,
            in_cycle: cycle.is_some(),
            import_problem: targets.contains(&Target::Problem),
            through: self.through,
        });
        if let (decide::Decision::Done(Verdict::ProjectError), Some((own, cycles))) =
            (self.decision, cycle)
        {
            let into = |k: usize| targets[k].module().is_some_and(|t| cycles[t] == Some(own));
            let notes = decide::notes(self, decide::Reason::Cycle(own.size), into);
            self.diagnostics.extend(notes);
        }
    }
}

/// Phase 1 for `written`, a module of package `p` read as `file`: its source (kept in
/// `cell`, which the local table borrows), tree, header checks and imports.
pub(crate) fn parse_one<'s>(
    project: &Project,
    p: usize,
    written: &ModuleSource,
    file: FileId,
    cell: &'s OnceLock<SourceText>,
) -> (Module, LocalInterner<'s>) {
    let (text, mut diags) = source_text(written.bytes.clone(), file);
    let source = cell.get_or_init(|| text);
    let opts = parse_options(&project.packages[p].name);
    let (mut tree, local, line_index) = parse_source(source, file, opts);
    diags.append(&mut tree.diagnostics);
    // Headers: a module of a source directory is named by its path and must say so; a
    // standalone file is named by its header.
    let header = header_name(&tree, source.bytes(), file);
    let header_span = header.as_ref().map(|&(_, span)| span);
    let name = match (header, written.in_source_dir) {
        (None, true) => {
            diags.push(Diagnostic::error(
                Phase::Syntax,
                codes::MODULE_NAME_MISSING,
                Span::new(file, 0, 0),
                format!(
                    "this module needs a header, such as `module {} exposing (..)`",
                    written.name
                ),
            ));
            written.name.clone()
        }
        (Some((header, span)), true) => {
            if header != written.name {
                diags.push(Diagnostic::error(
                    Phase::Syntax,
                    codes::MODULE_NAME_MISMATCH,
                    span,
                    format!(
                        "this file should be named after `{header}`, but its path says `{}`",
                        written.name
                    ),
                ));
            }
            written.name.clone()
        }
        (Some((header, _)), false) => header,
        (None, false) => "Main".to_owned(),
    };
    let ok = !diags.iter().any(|d| d.kind == DiagKind::Error && d.phase == Phase::Syntax);
    let analyzable = ok || tree.analyzable();
    let mut module = Module::new(project, p, file, name, tree, line_index);
    module.header = header_span;
    if analyzable {
        module.written = imports_of(&module.tree, source.bytes(), file, project, p);
    }
    module.diagnostics = diags;
    module.ok = ok;
    module.analyzable = analyzable;
    (module, local)
}

/// `source` lexed and parsed as `file`: its tree (its diagnostics still in it), the file-local
/// name table and the line index.
pub(crate) fn parse_source<'s>(
    source: &'s SourceText,
    file: FileId,
    opts: nuni_syntax::ParseOptions,
) -> (SyntaxTree, LocalInterner<'s>, LineIndex) {
    let (tree, local) = nuni_syntax::parse(nuni_syntax::lex(source, file), file, opts);
    let line_index = LineIndex::new(source.bytes(), &tree.tokens.cr_ranges);
    (tree, local, line_index)
}

/// The source text of a file; a file that is too large gets an empty text and a Limit.
pub(crate) fn source_text(bytes: Vec<u8>, file: FileId) -> (SourceText, Vec<Diagnostic>) {
    match SourceText::new(bytes) {
        Ok(s) => (s, Vec::new()),
        Err(e) => (
            SourceText::new(Vec::new()).expect("empty input"),
            vec![Diagnostic::limit(
                Phase::Syntax,
                codes::FILE_TOO_LARGE,
                Span::new(file, 0, 0),
                e.to_string(),
            )],
        ),
    }
}

/// The module name written in a header, if any, with its span.
pub(crate) fn header_name(tree: &SyntaxTree, src: &[u8], file: FileId) -> Option<(String, Span)> {
    let header = ast::Module::of(tree).header()?;
    module_name(tree, header.name()?, src, file)
}

/// The text and span of a header's or an import's module name.
fn module_name(
    tree: &SyntaxTree,
    name: ast::ModuleName<'_>,
    src: &[u8],
    file: FileId,
) -> Option<(String, Span)> {
    let (s, e) = tree.tokens.range(name.name()?);
    Some((
        String::from_utf8_lossy(&src[s as usize..e as usize]).into_owned(),
        Span::new(file, s, e),
    ))
}

/// A module's imports: its package's default imports (when elm/core is in its scope), then
/// its own, in source order.
fn imports_of(
    tree: &SyntaxTree,
    src: &[u8],
    file: FileId,
    project: &Project,
    package: usize,
) -> Vec<Import> {
    let mut out: Vec<Import> = defaults_of(project, package)
        .iter()
        .map(|d| Import { name: d.module.to_owned(), span: Span::new(file, 0, 0) })
        .collect();
    let mut imports = Vec::new();
    ast::Module::of(tree).imports_into(&mut imports);
    for i in imports.into_iter().filter_map(|i| ast::Import::cast(tree, i)) {
        if let Some((name, span)) = i.name().and_then(|n| module_name(tree, n, src, file)) {
            // Elm reports every problem of a name at its written import (`Build.hs:508-526`,
            // `regionDict`), the default import's included.
            for d in out.iter_mut().filter(|d| d.name == name && d.span.start == d.span.end) {
                d.span = span;
            }
            out.push(Import { name, span });
        }
    }
    out
}

/// A package's default imports. Elm requires elm/core in every project; a project built
/// without it (an in-memory test project) gets none rather than eleven failures. nuni's own
/// elm/core has no `Platform`, so its modules are not imported either.
pub fn defaults_of(project: &Project, package: usize) -> &'static [nuni_canon::ImportSpec] {
    let pkg = &project.packages[package];
    let core = pkg.direct_deps.iter().map(|&d| &project.packages[d]).find(|p| p.name == "elm/core");
    match core {
        Some(core) => {
            let platform = core.exposed.iter().any(|m| m == "Platform");
            nuni_canon::default_imports(&pkg.name, platform)
        }
        None => &[],
    }
}
