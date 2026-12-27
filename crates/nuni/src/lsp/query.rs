use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use nuni_base::{ByteRange, FileId, ModuleId, Symbol};
use nuni_driver::{ModuleOutcome, ProjectResult, Retain, Verdict};
use nuni_ir::{self as ir, GlobalRef, ItemKind, TypeId, TypeTable, TypeView};
use nuni_syntax::{NodeId, SourceText, SyntaxTree, TokenKind, ast, lex, unicode};

use super::names::{Definition, Names, Target, text};
use super::{Encoding, Json, Loaded, Reply, Server, Value, array, edit, project, quote, uri_of};

impl Server {
    pub(super) fn query(&self, method: &str, path: &Path, p: &Value) -> Reply {
        let mut loaded = match Loaded::load(path, &self.open) {
            Ok(loaded) => loaded,
            Err(_) => return Ok("null".into()),
        };
        let Some(source) = loaded.module(path) else { return Ok("null".into()) };
        let input = std::str::from_utf8(&source.bytes).unwrap_or_default();
        let pos = self.encoding.offset(input, p.at("position"));
        let completion = if method == "textDocument/completion" {
            let pos = pos.ok_or((-32602, "Missing completion position"))?;
            let (context, bytes) = Completion::prepare(input, pos);
            source.bytes = bytes;
            Some(context)
        } else {
            None
        };
        let result = loaded.check(Retain::TypedIr);
        let Some(m) = result
            .modules
            .iter()
            .find(|m| m.package == loaded.project.root && loaded.path(m).as_deref() == Some(path))
        else {
            return Ok("null".into());
        };
        if method == "textDocument/codeAction" {
            return Ok(self.encoding.actions(m, path, p));
        }
        let index = Index::new(&loaded, &result, self.encoding);
        if method == "textDocument/documentSymbol" {
            return Ok(index.symbols(m));
        }
        let pos = pos.ok_or((-32602, "Missing position"))?;
        if let Some(context) = completion {
            return Ok(index.complete(m, pos, context));
        }
        let site = index.names[m.id.0 as usize].at(pos);
        if method == "textDocument/hover" {
            return Ok(index.hover(m, pos, site).unwrap_or("null".into()));
        }
        let Some((_, target)) = site else { return Ok("null".into()) };
        match method {
            "textDocument/definition" => Ok(index
                .definition(target)
                .and_then(|d| index.location(&loaded, index.module(target.module()), d.at))
                .unwrap_or("null".into())),
            "textDocument/references" => Ok(index.references(
                &loaded,
                target,
                p.at("context").at("includeDeclaration") == &Value::Bool(true),
            )),
            "textDocument/rename" => {
                index.rename(&mut loaded, target, p.at("newName").as_str().unwrap_or_default())
            }
            _ => Ok("null".into()),
        }
    }
}

impl Encoding {
    fn actions(self, m: &ModuleOutcome, path: &Path, p: &Value) -> String {
        if let Some(only) = p.at("context").at("only").as_array()
            && !only.iter().any(|k| k.as_str() == Some("quickfix"))
        {
            return "[]".into();
        }
        let input = std::str::from_utf8(m.source.bytes()).unwrap_or_default();
        let start = self.offset(input, p.at("range").at("start")).unwrap_or(0);
        let end = self.offset(input, p.at("range").at("end")).unwrap_or(u32::MAX);
        let uri = quote(&uri_of(path));
        let mut actions = Vec::new();
        for d in m.diagnostics.iter().chain(&m.warnings) {
            if d.primary.end < start || d.primary.start > end {
                continue;
            }
            for fix in &d.fixes {
                let edits =
                    array(fix.edits.iter().map(|(at, new)| {
                        edit(&self.place(m, ByteRange::new(at.start, at.end)), new)
                    }));
                let title = quote(&fix.title);
                let diagnostic = self.diagnostic(m, d);
                actions.push(format!(r#"{{"title":{title},"kind":"quickfix","diagnostics":[{diagnostic}],"edit":{{"changes":{{{uri}:{edits}}}}}}}"#));
            }
        }
        array(actions)
    }
}

struct Index<'a> {
    result: &'a ProjectResult,
    names: Vec<Names>,
    encoding: Encoding,
}

impl<'a> Index<'a> {
    fn new(loaded: &Loaded, result: &'a ProjectResult, encoding: Encoding) -> Self {
        let names =
            result.modules.iter().map(|m| Names::collect(&loaded.project, result, m)).collect();
        Self { result, names, encoding }
    }

    fn module(&self, id: ModuleId) -> &ModuleOutcome {
        &self.result.modules[id.0 as usize]
    }

    fn definition(&self, target: Target) -> Option<&Definition> {
        self.names.get(target.module().0 as usize)?.defs.get(&target)
    }

    fn location(&self, loaded: &Loaded, m: &ModuleOutcome, at: ByteRange) -> Option<String> {
        let uri = quote(&uri_of(&loaded.location(m)?));
        let range = self.encoding.place(m, at);
        Some(format!(r#"{{"uri":{uri},"range":{range}}}"#))
    }

    fn name(&self, s: Symbol) -> &str {
        self.result.interner.resolve(s)
    }

    fn display(&self, table: &TypeTable, ty: TypeId) -> String {
        ir::display_type_within(table, ty, &self.result.interner, 2048, 8192)
    }

    /// A type with its context, over the variables `quant`.
    fn scheme(&self, table: &TypeTable, ty: TypeId, quant: &[TypeId], context: &[ir::Pred]) -> String {
        let context = self.result.context_names(context, |k| quant[k]);
        ir::display_scheme(table, ty, &context, &self.result.interner, 2048, 8192)
    }

    fn detail(&self, target: Target) -> Option<String> {
        let id = target.module();
        let m = self.module(id);
        let iface = &self.result.interfaces[id.0 as usize];
        let applied = |name, params: &[Symbol]| {
            std::iter::once(name)
                .chain(params.iter().copied())
                .map(|s| self.name(s))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let g = match target {
            Target::Module(_) => return Some(format!("module {}", m.name)),
            Target::Local(_, i) => {
                let t = m.typed.as_ref()?;
                let quant = &t.quants[t.local_quant.get(i)?.as_usize()];
                let context = t.local_context.get(i)?.of(&t.preds);
                return Some(self.scheme(&t.types, *t.local_type.get(i)?, quant, context));
            }
            Target::Global(g) => g,
        };
        let i = g.item.index() as usize;
        Some(match g.item.kind() {
            ItemKind::Value => {
                let t = m.typed.as_ref()?;
                let scheme = t.def_scheme.as_slice().get(i)?;
                self.scheme(&t.types, scheme.ty, t.quantifiers(*scheme), t.context(*scheme))
            }
            ItemKind::Union => {
                let u = iface.unions.get(i)?;
                applied(u.name, &u.params)
            }
            ItemKind::Alias => self.display(&iface.types, iface.aliases.get(i)?.body),
            ItemKind::Ctor => {
                let c = iface.ctors.get(i)?;
                let u = iface.unions.get(c.union as usize)?;
                let mut args = Vec::new();
                for &a in &c.args {
                    let ty = self.display(&iface.types, a);
                    args.push(if matches!(iface.types.view(a), TypeView::Fn(..)) {
                        format!("({ty})")
                    } else {
                        ty
                    });
                }
                args.push(applied(u.name, &u.params));
                args.join(" -> ")
            }
            ItemKind::Class => {
                let c = iface.classes.get(i)?;
                format!("class {}", applied(c.name, &[c.var]))
            }
            ItemKind::Method => {
                let s = iface.methods.get(i)?.scheme;
                self.scheme(&iface.types, s.ty, iface.quantifiers(s), iface.context(s))
            }
        })
    }

    fn hover(
        &self,
        m: &ModuleOutcome,
        pos: u32,
        site: Option<(ByteRange, Target)>,
    ) -> Option<String> {
        let mut doc = "";
        let mut detail = None;
        let mut at = None;
        let site = match site {
            Some((at, Target::Module(_)))
                if m.source.bytes().get(at.end as usize) == Some(&b'.') =>
            {
                self.names[m.id.0 as usize].at(at.end + 1).or(site)
            }
            _ => site,
        };
        if let Some((name, key)) = site
            && let Some(d) = self.definition(key)
        {
            at = Some(name);
            detail = self.detail(key);
            if let Some(span) = d.doc {
                doc = text(self.module(key.module()), span)
                    .trim_start_matches("{-|")
                    .trim_end_matches("-}")
                    .trim();
            }
        }
        if let Some(t) = &m.typed {
            let spans = &t.hir.expr_span;
            let expr = spans
                .iter_enumerated()
                .filter(|&(_, s)| s.start <= pos && pos < s.end)
                .min_by_key(|(_, s)| s.end - s.start);
            if let Some((e, &span)) = expr
                && at.is_none_or(|name| name.end == span.end && name.start >= span.start)
            {
                let ty = self.display(&t.types, t.expr_type[e]);
                if ty != "?" || detail.is_none() {
                    detail = Some(ty);
                    at = Some(span);
                }
            }
        }
        let range = self.encoding.place(m, at?);
        let mut value = format!("```nuni\n{}\n```", detail?);
        if !doc.is_empty() {
            value.push_str("\n\n");
            value.push_str(doc);
        }
        Some(format!(
            r#"{{"contents":{{"kind":"markdown","value":{}}},"range":{range}}}"#,
            quote(&value)
        ))
    }

    fn symbols(&self, m: &ModuleOutcome) -> String {
        let mut defs: Vec<_> = self.names[m.id.0 as usize].defs.iter().collect();
        defs.sort_by_key(|(_, d)| d.at);
        let mut symbols = Vec::new();
        for (&key, d) in defs {
            let Target::Global(g) = key else { continue };
            let kind = match g.item.kind() {
                ItemKind::Value => 12,
                ItemKind::Ctor => 9,
                ItemKind::Alias => 23,
                ItemKind::Union => 10,
                ItemKind::Class => 11,
                ItemKind::Method => 6,
            };
            let range = self.encoding.place(m, d.extent);
            let selection = self.encoding.place(m, d.at);
            let name = quote(self.name(d.name));
            let detail = quote(&self.detail(key).unwrap_or_default());
            symbols.push(format!(r#"{{"name":{name},"kind":{kind},"detail":{detail},"range":{range},"selectionRange":{selection}}}"#));
        }
        array(symbols)
    }

    fn references(&self, loaded: &Loaded, key: Target, include: bool) -> String {
        let mut locations = Vec::new();
        for m in &self.result.modules {
            if m.package != loaded.project.root && !(include && m.id == key.module()) {
                continue;
            }
            for (&at, &target) in &self.names[m.id.0 as usize].sites {
                if target != key {
                    continue;
                }
                let declaration =
                    m.id == key.module() && self.definition(key).is_some_and(|d| d.at == at);
                if declaration && !include || !declaration && m.package != loaded.project.root {
                    continue;
                }
                if let Some(location) = self.location(loaded, m, at) {
                    locations.push(location);
                }
            }
        }
        array(locations)
    }

    fn rename(&self, loaded: &mut Loaded, key: Target, new: &str) -> Reply {
        let refusal = (-32602, "This name cannot be renamed");
        let clash = (-32602, "The new name would clash with or capture another name");
        let home = self.module(key.module());
        if home.package != loaded.project.root
            || loaded.path(home).is_some_and(|p| project::dependency(&p))
        {
            return Err((-32602, "Cannot rename a dependency"));
        }
        let kind = match key {
            Target::Module(_) => return Err(refusal),
            Target::Global(g) if !matches!(g.item.kind(), ItemKind::Value | ItemKind::Method) => {
                TokenKind::UpperName
            }
            _ => TokenKind::LowerName,
        };
        let src = SourceText::new(new.as_bytes().to_vec()).map_err(|_| refusal)?;
        if lex(&src, FileId(0)).tokens.kind != [kind] {
            return Err((-32602, "Invalid name"));
        }
        if let Target::Local(_, local) = key
            && let Some(t) = &home.typed
            && t.hir.pats.iter().any(
                |pat| matches!(*pat,ir::PatKind::Record(ids) if t.hir.ids(ids).any(|l|l==local)),
            )
        {
            // A destructured field is both a binder and a record label.
            return Err(refusal);
        }
        let mut changes = Vec::new();
        for m in &self.result.modules {
            if m.package != loaded.project.root {
                continue;
            }
            let names = &self.names[m.id.0 as usize];
            let uses: Vec<_> =
                names.sites.iter().filter_map(|(&at, &k)| (k == key).then_some(at)).collect();
            if uses.is_empty() {
                continue;
            }
            let path = loaded.path(m).ok_or(refusal)?;
            let source = loaded.module(&path).ok_or(refusal)?;
            let mut bytes = Vec::new();
            let mut last = 0;
            let mut edits = Vec::new();
            let short = m.tree.as_ref().map(short_fields).unwrap_or_default();
            for at in uses {
                let new = if short.contains(&at.start) {
                    // The field keeps its name: `{ old }` is `{ old = new }`.
                    format!("{} = {new}", text(m, at))
                } else {
                    new.to_owned()
                };
                bytes.extend_from_slice(&source.bytes[last..at.start as usize]);
                bytes.extend_from_slice(new.as_bytes());
                last = at.end as usize;
                edits.push(edit(&self.encoding.place(m, at), &new));
            }
            bytes.extend_from_slice(&source.bytes[last..]);
            source.bytes = bytes;
            changes.push(format!("{}:{}", quote(&uri_of(&path)), array(edits)));
        }
        // A successful check alone misses capture. A rename must also leave every use
        // pointing to the same declaration (module and slot in source order).
        let after = loaded.check(Retain::TypedIr);
        for m in after.modules.iter().filter(|m| m.package == loaded.project.root) {
            let before = &self.names[m.id.0 as usize];
            let names = Names::collect(&loaded.project, &after, m);
            if m.verdict != Verdict::Accept {
                return Err(if self.module(m.id).verdict == Verdict::Accept {
                    clash
                } else {
                    (-32602, "Cannot verify a rename while the project has errors")
                });
            }
            if !names.sites.values().eq(before.sites.values()) {
                return Err(clash);
            }
        }
        Ok(format!(r#"{{"changes":{{{}}}}}"#, changes.join(",")))
    }
}

/// Where the fields without a value start, as in `{ name }`.
fn short_fields(tree: &SyntaxTree) -> HashSet<u32> {
    let fields = (0..tree.nodes.len()).filter_map(|i| ast::EField::cast(tree, NodeId(i as u32)));
    let short = fields.filter(|f| f.value().is_none()).filter_map(|f| f.name());
    short.map(|name| tree.tokens.range(name).0).collect()
}

enum Completion {
    Scope,
    Module(String),
    Record(u32),
}

impl Completion {
    fn prepare(input: &str, pos: u32) -> (Self, Vec<u8>) {
        let name = |c: char| c.is_alphanumeric() || c == '_' || unicode::is_continue(c as u32);
        let left = &input[..pos as usize];
        let before = left.trim_end_matches(name);
        let mut bytes = input.as_bytes().to_vec();
        let Some(receiver) = before.strip_suffix('.') else {
            if (left.ends_with(char::is_whitespace) || left.ends_with('=') || left.ends_with("->"))
                && input[pos as usize..].lines().next().unwrap_or("").trim().is_empty()
            {
                bytes.splice(pos as usize..pos as usize, br#"Debug.todo "" "#.iter().copied());
            }
            return (Self::Scope, bytes);
        };
        let prefix = receiver.rsplit(|c| !name(c) && c != '.').next().unwrap_or_default();
        let end = input.len() - input[pos as usize..].trim_start_matches(name).len();
        if prefix.split('.').all(unicode::is_upper_name) {
            bytes[receiver.len()..end].fill(b' ');
            return (Self::Module(prefix.into()), bytes);
        }

        // Let the parser find the receiver, even in `(f x).` or `a.b.`. Check it as
        // an ignored argument so the expected field type cannot constrain the record.
        bytes.splice(before.len()..end, b"x".iter().copied());
        let tree = nuni_driver::parse_file(bytes.clone()).tree;
        for i in 0..tree.nodes.len() {
            let Some(access) = ast::EAccess::cast(&tree, NodeId(i as u32)) else { continue };
            if let Some(field) = access.field()
                && tree.tokens.range(field).0 as usize == before.len()
                && let Some(record) = access.record()
            {
                let start = tree.extent(record).start as usize;
                let probe = r#"((\_ -> Debug.todo "") "#;
                let wrapped = format!("{probe}{})", &receiver[start..]);
                bytes.splice(start..before.len() + 1, wrapped.bytes());
                return (Self::Record((start + 1) as u32), bytes);
            }
        }
        (Self::Scope, bytes)
    }
}

impl Index<'_> {
    fn complete(&self, m: &ModuleOutcome, pos: u32, context: Completion) -> String {
        let names = &self.names[m.id.0 as usize];
        let mut items = BTreeMap::new();
        let mut add = |key: Target| {
            let Some(d) = self.definition(key) else { return };
            let Some(detail) = self.detail(key) else { return };
            let kind = match key {
                Target::Local(..) => 6,
                Target::Global(g) => match g.item.kind() {
                    ItemKind::Value => 3,
                    ItemKind::Ctor => 4,
                    ItemKind::Union => 13,
                    ItemKind::Alias => 22,
                    ItemKind::Class => 8,
                    ItemKind::Method => 2,
                },
                Target::Module(_) => 9,
            };
            // A type and its constructor often have the same spelling.
            let name = self.name(d.name);
            if kind == 13 && matches!(items.get(name), Some((4, _))) {
                return;
            }
            items.insert(name, (kind, detail));
        };
        match context {
            Completion::Module(prefix) => {
                if let Some(&module) = names.prefixes.get(&prefix) {
                    for &(_, item) in &self.result.interfaces[module.0 as usize].by_name {
                        add(Target::Global(GlobalRef { module, item }));
                    }
                }
            }
            Completion::Record(start) => {
                let Some(t) = &m.typed else { return "[]".into() };
                let h = &t.hir;
                for (e, kind) in h.exprs.iter_enumerated() {
                    let ir::ExprKind::Call { args, .. } = *kind else { continue };
                    if h.expr_span[e].start != start || args.len != 1 {
                        continue;
                    }
                    let mut ty = t.expr_type[h.at(args, 0)];
                    while let TypeView::Record { fields, ext, .. } =
                        t.types.view(t.types.unalias(ty))
                    {
                        for &(name, field) in fields {
                            items.insert(self.name(name), (5, self.display(&t.types, field)));
                        }
                        let Some(next) = ext else { break };
                        ty = next;
                    }
                }
            }
            Completion::Scope => {
                for &key in &names.imported {
                    add(key);
                }
                for (&key, d) in &names.defs {
                    match key {
                        Target::Module(_) => continue,
                        Target::Local(..)
                            if !d.scope.is_some_and(|s| s.start <= pos && pos <= s.end) =>
                        {
                            continue;
                        }
                        _ => add(key),
                    }
                }
                for (prefix, &id) in &names.prefixes {
                    items
                        .entry(prefix)
                        .or_insert_with(|| (9, format!("module {}", self.module(id).name)));
                }
            }
        }
        array(items.into_iter().map(|(name, (kind, detail))| {
            format!(r#"{{"label":{},"kind":{kind},"detail":{}}}"#, quote(name), quote(&detail))
        }))
    }
}
