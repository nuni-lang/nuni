//! Freezing: the solved variables into the module's hash-consed `TypeTable`, with schemes
//! and instantiation rows (the typed IR).

use super::*;

/// The most type nodes a mismatch message prints of each type (and about 400 bytes).
const MESSAGE_TYPE_NODES: usize = 60;

/// Each variable's frozen type, by root: a slice over every variable when the module is
/// frozen, a map when only a few are (an error's types, [`Infer::show_pair`]).
pub(super) trait Memo {
    fn get(&self, r: u32) -> Option<TypeId>;
    fn set(&mut self, r: u32, t: TypeId);
}

impl Memo for [Option<TypeId>] {
    fn get(&self, r: u32) -> Option<TypeId> {
        self[r as usize]
    }
    fn set(&mut self, r: u32, t: TypeId) {
        self[r as usize] = Some(t);
    }
}

impl Memo for HashMap<u32, TypeId> {
    fn get(&self, r: u32) -> Option<TypeId> {
        self.get(&r).copied()
    }
    fn set(&mut self, r: u32, t: TypeId) {
        self.insert(r, t);
    }
}

impl Infer<'_> {
    pub(super) fn freeze<M: Memo + ?Sized>(
        &mut self,
        v: u32,
        table: &mut TypeTable,
        memo: &mut M,
        depth: u32,
    ) -> TypeId {
        // Charged per visit, memo hits too: a record of n fields costs n (I5, for the messages'
        // freezes; the module's own freeze runs after inference, where the budget no longer
        // decides anything).
        self.work += 1;
        let r = self.find(v);
        if let Some(t) = memo.get(r) {
            return t;
        }
        let node = if depth >= MAX_TYPE_DEPTH {
            // Reported once the module is frozen (I5: never a silent cut).
            self.freeze_cut = true;
            TypeNode::Error
        } else {
            match self.content[r as usize] {
                Content::Flex(class) => TypeNode::Var { id: r, class, name: None },
                Content::Rigid(name, class) => TypeNode::Var { id: r, class, name: Some(name) },
                Content::Fn(a, b) => {
                    let a = self.freeze(a, table, memo, depth + 1);
                    let b = self.freeze(b, table, memo, depth + 1);
                    TypeNode::Fn(a, b)
                }
                Content::App(c, start, len) => {
                    let con = self.cons[c as usize];
                    let args = self
                        .members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect();
                    TypeNode::App(con, args)
                }
                Content::Tuple(start, len) => TypeNode::Tuple(
                    self.members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect(),
                ),
                Content::Unit => TypeNode::Unit,
                Content::EmptyRecord => TypeNode::Record(Box::new(RecordType {
                    fields: Vec::new(),
                    ext: None,
                    written_ext: false,
                })),
                Content::Record(start, len, ext) => {
                    // Segment by segment: the rest of the row first, then this segment over it,
                    // memoized by both (instances of one shared range freeze it once).
                    let rest = self.freeze(ext, table, memo, depth + 1);
                    if let Some(&t) = self.record_memo.get(&(start, len, rest)) {
                        memo.set(r, t);
                        return t;
                    }
                    let mut fields: Vec<(Symbol, TypeId)> = (start..start + len)
                        .map(|k| {
                            let (f, x) = self.fpool[k as usize];
                            (f, self.freeze(x, table, memo, depth + 1))
                        })
                        .collect();
                    fields.sort_by_key(|&(f, _)| f);
                    let ext = match table.view(rest) {
                        TypeView::Record { fields: more, ext, .. } => {
                            // A field the rest repeats keeps this (outer) segment's type.
                            let own = fields.len();
                            for &(f, x) in more {
                                if fields[..own].binary_search_by_key(&f, |&(g, _)| g).is_err() {
                                    fields.push((f, x));
                                }
                            }
                            ext
                        }
                        TypeView::Var { .. } | TypeView::Error => Some(rest),
                        // A row that ends anywhere else is the poison type (a mismatch).
                        _ => Some(table.intern(TypeNode::Error)),
                    };
                    fields.sort_by_key(|&(f, _)| f);
                    let t = table.intern(TypeNode::Record(Box::new(RecordType {
                        fields,
                        ext,
                        written_ext: false,
                    })));
                    self.record_memo.insert((start, len, rest), t);
                    memo.set(r, t);
                    return t;
                }
                Content::Error => TypeNode::Error,
            }
        };
        // Variables are unique by identity and frozen once each (the memo): no hashing.
        let t = match node {
            TypeNode::Var { id, class, name } => table.push_var(id, class, name),
            other => table.intern(other),
        };
        memo.set(r, t);
        t
    }

    /// `actual` and `expected` as types are written, for a mismatch's message: frozen into a
    /// table of their own (the module's freeze memo and its record memo are left as they are),
    /// the freeze charged to the work budget, each printed up to [`MESSAGE_TYPE_NODES`]
    /// nodes and about 400 bytes (I5: a message's size grows with neither the types nor their
    /// names).
    pub(super) fn show_pair(&mut self, actual: u32, expected: u32) -> (String, String) {
        let records = std::mem::take(&mut self.record_memo);
        let cut = self.freeze_cut;
        let mut table = TypeTable::default();
        let mut memo: HashMap<u32, TypeId> = HashMap::default();
        let a = self.freeze(actual, &mut table, &mut memo, 0);
        let e = self.freeze(expected, &mut table, &mut memo, 0);
        self.record_memo = records;
        self.freeze_cut = cut;
        let show =
            |t| nuni_ir::display_type_within(&table, t, self.interner, MESSAGE_TYPE_NODES, 400);
        (show(a), show(e))
    }
}
