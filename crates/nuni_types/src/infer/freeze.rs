//! Freezing: solved variables into the module's hash-consed `TypeTable` (the typed IR's types,
//! schemes and instantiation rows), as Elm reads a solved variable back into a type
//! (`compiler/src/Type/Type.hs:337`, `toAnnotation`). Each root is frozen once (a memo by
//! variable), equal structures share one `TypeId` (hash-consing), and a variable keeps its
//! identity (`TypeNode::Var`'s `id`). A record row is frozen segment by segment and merged
//! into one record type, the outer occurrence of a repeated field kept, as `flatten` does.

use super::*;

/// Each variable's frozen type, by root: an array over every variable when the module is
/// frozen, a map when only a few are (an error's types, [`Infer::show_pair`]).
pub(super) trait Memo {
    fn get(&self, r: Var) -> Option<TypeId>;
    fn set(&mut self, r: Var, t: TypeId);
}

impl Memo for IndexVec<Var, Option<TypeId>> {
    fn get(&self, r: Var) -> Option<TypeId> {
        self[r]
    }
    fn set(&mut self, r: Var, t: TypeId) {
        self[r] = Some(t);
    }
}

impl Memo for HashMap<Var, TypeId> {
    fn get(&self, r: Var) -> Option<TypeId> {
        self.get(&r).copied()
    }
    fn set(&mut self, r: Var, t: TypeId) {
        self.insert(r, t);
    }
}

impl Infer<'_> {
    /// `v` frozen into `table`. Its per-`Content` rebuild is kept apart from
    /// [`Infer::instantiate`]'s and [`Infer::import_type`]'s by measurement (see the former).
    pub(super) fn freeze<M: Memo + ?Sized>(
        &mut self,
        v: Var,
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
            match self.resolved(r) {
                Content::Flex => TypeNode::Var {
                    id: r.as_u32(),
                    name: None,
                    number: self.showing && self.numeric.contains(&r),
                },
                Content::Rigid(name) => TypeNode::Var { id: r.as_u32(), name: Some(name), number: false },
                Content::Fn(a, b) => {
                    let a = self.freeze(a, table, memo, depth + 1);
                    let b = self.freeze(b, table, memo, depth + 1);
                    TypeNode::Fn(a, b)
                }
                Content::App(c, args) => {
                    let con = self.cons[c as usize];
                    let args = self
                        .members(args)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect();
                    TypeNode::App(con, args)
                }
                Content::VarApp(f, args) => {
                    let f = self.freeze(f, table, memo, depth + 1);
                    let args = self
                        .members(args)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect();
                    match table.view(f) {
                        TypeView::Var { .. } => TypeNode::VarApp(f, args),
                        // Cut at the depth.
                        _ => TypeNode::Error,
                    }
                }
                Content::Tuple(members) => TypeNode::Tuple(
                    self.members(members)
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
                Content::Record(own, ext) => {
                    // Segment by segment: the rest of the row first, then this segment over it,
                    // memoized by both (instances of one shared range freeze it once).
                    let rest = self.freeze(ext, table, memo, depth + 1);
                    if let Some(&t) = self.record_memo.get(&(own, rest)) {
                        memo.set(r, t);
                        return t;
                    }
                    let mut fields: Vec<(Symbol, TypeId)> = own
                        .indices()
                        .map(|k| {
                            let (f, x) = self.fpool[k];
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
                    self.record_memo.insert((own, rest), t);
                    memo.set(r, t);
                    return t;
                }
                Content::Error => TypeNode::Error,
            }
        };
        // Variables are unique by identity and frozen once each (the memo): no hashing.
        let t = match node {
            TypeNode::Var { id, name, number } => table.push_var(id, name, number),
            other => table.intern(other),
        };
        memo.set(r, t);
        t
    }

    /// Freezes the generic variables recorded in `range` onto `quants`; their range there.
    pub(super) fn freeze_gen(
        &mut self,
        range: VarRange,
        table: &mut TypeTable,
        memo: &mut IndexVec<Var, Option<TypeId>>,
        quants: &mut Vec<TypeId>,
    ) -> nuni_ir::Range<TypeId> {
        let start = quants.len() as u32;
        for k in range.indices() {
            let g = self.gen_pool[k];
            quants.push(self.freeze(g, table, memo, 0));
        }
        nuni_ir::Range::new(start, quants.len() as u32 - start)
    }

    /// `actual` and `expected` as types are written, for a mismatch's message: frozen into a
    /// table of their own (the module's freeze memo and its record memo are left as they are),
    /// the freeze charged to the work budget, each printed within the message bounds
    /// ([`messages::show_type`]). Its freeze's depth cut is silent, by design (plan E6-D3): it
    /// bounds a message, which shows the first nodes only, not a type the module records, so
    /// it is no `Limit` (`a_mismatch_message_cuts_its_types_silently`,
    /// `nuni_driver/tests/limits.rs`).
    pub(super) fn show_pair(&mut self, actual: Var, expected: Var) -> (String, String) {
        let mut shown = self.show_types(&[actual, expected]).into_iter();
        (shown.next().expect("two types"), shown.next().expect("two types"))
    }

    /// `vars` as types are written, for a message: frozen into one table of their own (so a
    /// variable they share prints alike), as [`Infer::show_pair`] does.
    pub(super) fn show_types(&mut self, vars: &[Var]) -> Vec<String> {
        let records = std::mem::take(&mut self.record_memo);
        let cut = self.freeze_cut;
        let mut table = TypeTable::default();
        let mut memo: HashMap<Var, TypeId> = HashMap::default();
        let showing = std::mem::replace(&mut self.showing, true);
        let frozen: Vec<TypeId> =
            vars.iter().map(|&v| self.freeze(v, &mut table, &mut memo, 0)).collect();
        self.showing = showing;
        self.record_memo = records;
        self.freeze_cut = cut;
        frozen.into_iter().map(|t| messages::show_type(&table, t, self.interner)).collect()
    }
}
