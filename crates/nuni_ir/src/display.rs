//! Types printed as they are written, bounded in nodes and bytes so the work and the text do not
//! grow with a shared type's tree.

use nuni_base::Symbol;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::*;

/// The most type nodes [`display_type`] prints; a larger expansion of a shared type ends in
/// `…` (a type that is small as a DAG can be exponential as a tree).
pub const DISPLAY_NODE_LIMIT: usize = 100_000;

/// Prints a type as it is written: arrows right-associative, a function argument parenthesized,
/// annotation variables under their written names, other variables named `a`, `b`, … in order of
/// first appearance; those of an error's numbers `number`, `number1`, ….
pub fn display_type(table: &TypeTable, ty: TypeId, interner: &nuni_base::Interner) -> String {
    display_type_within(table, ty, interner, DISPLAY_NODE_LIMIT, usize::MAX)
}

/// [`display_type`], printing at most `limit` type nodes and about `max_bytes` bytes (a name
/// is cut on a character boundary), then `…`: the work and the text do not grow with the
/// type's size or its names' lengths.
pub fn display_type_within(
    table: &TypeTable,
    ty: TypeId,
    interner: &nuni_base::Interner,
    limit: usize,
    max_bytes: usize,
) -> String {
    display(table, ty, &[], interner, limit, max_bytes, &HashSet::default())
}

/// [`display_type_within`] for one of a few types that are shown together, in a table of their
/// own: of names that several have, the module too, `File.Error` and `Archive.Error`.
pub fn display_type_apart(
    table: &TypeTable,
    ty: TypeId,
    interner: &nuni_base::Interner,
    limit: usize,
    max_bytes: usize,
) -> String {
    display(table, ty, &[], interner, limit, max_bytes, &table.shared_names())
}

/// [`display_type_within`] with a context in front, each class by its name with the variable
/// it is on: `(Num a, Ord a) => a -> a`.
pub fn display_scheme(
    table: &TypeTable,
    ty: TypeId,
    context: &[(Symbol, TypeId)],
    interner: &nuni_base::Interner,
    limit: usize,
    max_bytes: usize,
) -> String {
    display(table, ty, context, interner, limit, max_bytes, &HashSet::default())
}

fn display(
    table: &TypeTable,
    ty: TypeId,
    context: &[(Symbol, TypeId)],
    interner: &nuni_base::Interner,
    limit: usize,
    max_bytes: usize,
    shared: &HashSet<Symbol>,
) -> String {
    struct Names<'a> {
        interner: &'a nuni_base::Interner,
        shared: &'a HashSet<Symbol>,
        given: HashMap<u32, String>,
        limit: usize,
        max_bytes: usize,
        nodes: usize,
        plain: usize,
        numbers: usize,
    }
    impl Names<'_> {
        /// Whether the node or byte limit is reached: a list of parts stops there (after the
        /// `…`).
        fn spent(&self, out: &str) -> bool {
            self.nodes > self.limit || out.len() >= self.max_bytes
        }

        /// Writes `name`, cut to the bytes left (on a character boundary, then `…`).
        fn put(&self, out: &mut String, name: &str) {
            let left = self.max_bytes.saturating_sub(out.len());
            if name.len() <= left {
                out.push_str(name);
            } else {
                let cut = name.floor_char_boundary(left);
                out.push_str(&name[..cut]);
                out.push('…');
            }
        }

        fn of(&mut self, id: u32, name: Option<Symbol>, number: bool) -> String {
            if let Some(n) = self.given.get(&id) {
                return n.clone();
            }
            let n = match name {
                Some(s) => {
                    // Copied at most `max_bytes` of (a written name can be any length).
                    let name = self.interner.resolve(s);
                    let cut = name.floor_char_boundary(self.max_bytes);
                    name[..cut].to_owned()
                }
                None if number => {
                    let k = self.numbers;
                    self.numbers += 1;
                    if k == 0 { "number".to_owned() } else { format!("number{k}") }
                }
                None => {
                    let k = self.plain;
                    self.plain += 1;
                    let letter = (b'a' + (k % 26) as u8) as char;
                    if k < 26 { letter.to_string() } else { format!("{letter}{}", k / 26) }
                }
            };
            self.given.insert(id, n.clone());
            n
        }
    }
    /// `head arg …`, an argument parenthesized unless it is atomic.
    fn applied(
        t: &TypeTable,
        head: &str,
        args: &[TypeId],
        names: &mut Names<'_>,
        out: &mut String,
        depth: u32,
    ) {
        names.put(out, head);
        for a in args {
            out.push(' ');
            let atomic = match t.view(*a) {
                TypeView::Var { .. }
                | TypeView::Unit
                | TypeView::Tuple(_)
                | TypeView::Record { .. } => true,
                TypeView::App(_, xs) => xs.is_empty(),
                TypeView::Alias { args, .. } => args.is_empty(),
                _ => false,
            };
            if !atomic {
                out.push('(');
            }
            go(t, *a, names, out, depth + 1);
            if !atomic {
                out.push(')');
            }
        }
    }
    fn go(t: &TypeTable, ty: TypeId, names: &mut Names<'_>, out: &mut String, depth: u32) {
        names.nodes += 1;
        // An output bound, like the node cap: a frozen type shares nodes, so a path through
        // it may pass the depth a type is built to.
        if depth > nuni_base::MAX_TYPE_DEPTH || names.spent(out) {
            if !out.ends_with('…') {
                out.push('…');
            }
            return;
        }
        match t.view(ty) {
            TypeView::Var { id, name, number } => {
                let n = names.of(id, name, number);
                names.put(out, &n);
            }
            TypeView::App(TyCon { module, name, .. }, args)
            | TypeView::Alias { con: TyCon { module, name, .. }, args, .. } => {
                let interner = names.interner;
                if names.shared.contains(&name) {
                    names.put(out, interner.resolve(module));
                    out.push('.');
                }
                applied(t, interner.resolve(name), args, names, out, depth)
            }
            TypeView::VarApp(f, args) => {
                let head = match t.view(f) {
                    TypeView::Var { id, name, number } => names.of(id, name, number),
                    _ => "?".to_owned(),
                };
                applied(t, &head, args, names, out, depth)
            }
            TypeView::Fn(a, b) => {
                let wrap = matches!(t.view(a), TypeView::Fn(..));
                if wrap {
                    out.push('(');
                }
                go(t, a, names, out, depth + 1);
                if wrap {
                    out.push(')');
                }
                out.push_str(" -> ");
                go(t, b, names, out, depth + 1);
            }
            TypeView::Unit => out.push_str("()"),
            TypeView::Tuple(xs) => {
                out.push_str("( ");
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    go(t, *x, names, out, depth + 1);
                    if names.spent(out) {
                        break;
                    }
                }
                out.push_str(" )");
            }
            TypeView::Record { fields, ext, .. } => {
                if fields.is_empty() && ext.is_none() {
                    out.push_str("{}");
                } else {
                    out.push_str("{ ");
                    if let Some(e) = ext {
                        go(t, e, names, out, depth + 1);
                        out.push_str(" | ");
                    }
                    // Fields by name (I12: never by symbol order).
                    let mut fs: Vec<&(Symbol, TypeId)> = fields.iter().collect();
                    fs.sort_by(|a, b| names.interner.resolve(a.0).cmp(names.interner.resolve(b.0)));
                    for (i, (f, ft)) in fs.into_iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        names.put(out, names.interner.resolve(*f));
                        out.push_str(" : ");
                        go(t, *ft, names, out, depth + 1);
                        if names.spent(out) {
                            break;
                        }
                    }
                    out.push_str(" }");
                }
            }
            TypeView::Error => out.push('?'),
        }
    }
    let mut names = Names {
        interner,
        shared,
        given: HashMap::default(),
        limit,
        max_bytes,
        nodes: 0,
        plain: 0,
        numbers: 0,
    };
    let mut out = String::new();
    go(table, ty, &mut names, &mut out, 0);
    if context.is_empty() {
        return out;
    }
    let mut given = String::new();
    for (k, &(class, var)) in context.iter().enumerate() {
        if k > 0 {
            given.push_str(", ");
        }
        applied(table, interner.resolve(class), &[var], &mut names, &mut given, 0);
    }
    match context.len() {
        1 => format!("{given} => {out}"),
        _ => format!("({given}) => {out}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bounded_display_cuts_names_on_character_boundaries() {
        let mut interner = nuni_base::Interner::new();
        let mut t = TypeTable::default();
        let wide = interner.intern(&"é".repeat(1_000));
        let con = TyCon { name: wide, ..TyCon::INT };
        let ty = t.intern(TypeNode::App(con, Vec::new()));
        for max in [0, 1, 2, 3, 41] {
            let shown = display_type_within(&t, ty, &interner, 60, max);
            assert!(shown.len() <= max + '…'.len_utf8(), "{max}: {} bytes", shown.len());
            assert!(shown.ends_with('…'), "{shown}");
        }
        assert_eq!(display_type(&t, ty, &interner), "é".repeat(1_000));
    }
}
