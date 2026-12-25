//! The instantiations a constrained `let` group is evaluated at, in the order monomorphization
//! copies it (`language.md`, *Monomorphization and class resolution*): the closed
//! instantiations of its members' uses in its body, in evaluation order, then those of the uses
//! in each copy's values, copy by copy; a group nested in the walk is copied the same way, its
//! body first, and one without a context and without uses once, at its quantifiers' defaults.
//! A constrained group nothing uses has no copy.
//!
//! The interpreter is the oracle monomorphization is tested against, so it finds the order on
//! its own: this walk shares no code with monomorphization's copier. Bodies nest arbitrarily
//! deep, so the walk keeps its own stack.

use nuni_base::Range;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::ir::{Body, Expr, ExprId, VarId};
use crate::types::{TypeId, Types};

/// The images of a group's quantifiers: one copy's instantiation.
pub(super) type Key = Box<[TypeId]>;

/// A substitution of closed types for quantifiers, and the images of the types closed under
/// it so far.
pub(super) struct Scope {
    pub(super) pairs: Vec<(TypeId, TypeId)>,
    pub(super) memo: HashMap<TypeId, TypeId>,
}

impl Scope {
    pub(super) fn new(pairs: Vec<(TypeId, TypeId)>) -> Scope {
        Scope { memo: pairs.iter().copied().collect(), pairs }
    }
}

/// A polymorphic `let` or `letrec`'s members with their values, and their quantifiers
/// together, sorted.
pub(super) struct Members {
    pub(super) members: Vec<(VarId, ExprId)>,
    pub(super) quant: Vec<TypeId>,
}

/// The members of `binding`, `None` if it binds no polymorphic variable.
pub(super) fn group(body: &Body, binding: ExprId) -> Option<Members> {
    let members: Vec<(VarId, ExprId)> = match body.exprs[binding] {
        Expr::Let { var, value, .. } => vec![(var, value)],
        Expr::LetRec { binds, .. } => body.pairs(binds).collect(),
        _ => return None,
    };
    let mut quant: Vec<TypeId> =
        members.iter().flat_map(|&(v, _)| body.ids(body.vars[v].quant)).collect();
    if quant.is_empty() {
        return None;
    }
    quant.sort_unstable();
    quant.dedup();
    Some(Members { members, quant })
}

/// The key of a use of `v`, a member of a group quantified over `quant`, at `inst` (none: at
/// its own type), its types closed under `memo`'s substitution.
pub(super) fn key(
    body: &Body,
    types: &mut Types,
    memo: &mut HashMap<TypeId, TypeId>,
    quant: &[TypeId],
    v: VarId,
    inst: Range<TypeId>,
) -> Key {
    let own: Vec<TypeId> = body.ids(body.vars[v].quant).collect();
    let images: Vec<TypeId> = if inst.len == 0 { own.clone() } else { body.ids(inst).collect() };
    let at = |q: TypeId| own.iter().position(|&x| x == q).map_or(q, |i| images[i]);
    quant.iter().map(|&q| types.close(at(q), memo)).collect()
}

/// The instantiations constrained group `binding` is evaluated at, under substitution `scope`.
pub(super) fn instantiations(
    body: &Body,
    types: &mut Types,
    binding: ExprId,
    scope: &[(TypeId, TypeId)],
) -> Vec<Key> {
    let mut walk = Walk {
        body,
        types,
        groups: Vec::new(),
        member: HashMap::default(),
        scopes: vec![Scope::new(scope.to_vec())],
        tasks: vec![Task::Visit(binding)],
        scratch: Vec::new(),
    };
    walk.run()
}

/// A group being walked.
struct Group {
    quant: Vec<TypeId>,
    members: Vec<(VarId, ExprId)>,
    constrained: bool,
    /// The substitution where it is.
    scope: Vec<(TypeId, TypeId)>,
    /// Its copies' keys, in the order found.
    keys: Vec<Key>,
    found: HashSet<Key>,
    /// Copies whose values are walked or scheduled.
    next: usize,
}

enum Task {
    Visit(ExprId),
    /// Schedule the innermost group's next copy, or end it.
    Next,
    Enter(Vec<(TypeId, TypeId)>),
    Leave,
}

struct Walk<'a> {
    body: &'a Body,
    types: &'a mut Types,
    groups: Vec<Group>,
    member: HashMap<VarId, usize>,
    /// The substitutions in force, innermost last.
    scopes: Vec<Scope>,
    tasks: Vec<Task>,
    scratch: Vec<ExprId>,
}

impl Walk<'_> {
    fn run(&mut self) -> Vec<Key> {
        while let Some(task) = self.tasks.pop() {
            match task {
                Task::Visit(e) => self.visit(e),
                Task::Next => {
                    if let Some(keys) = self.next() {
                        return keys;
                    }
                }
                Task::Enter(pairs) => self.scopes.push(Scope::new(pairs)),
                Task::Leave => drop(self.scopes.pop()),
            }
        }
        unreachable!("the walk ends with its group")
    }

    fn visit(&mut self, e: ExprId) {
        let b = self.body;
        if let Expr::Local(v, inst) = b.exprs[e] {
            if let Some(&g) = self.member.get(&v) {
                let memo = &mut self.scopes.last_mut().expect("a scope").memo;
                let key = key(b, self.types, memo, &self.groups[g].quant, v, inst);
                let group = &mut self.groups[g];
                if group.found.insert(key.clone()) {
                    group.keys.push(key);
                }
            }
            return;
        }
        if let Some(Members { members, quant }) = group(b, e) {
            let g = self.groups.len();
            for &(v, _) in &members {
                self.member.insert(v, g);
            }
            let constrained = members.iter().any(|&(v, _)| b.vars[v].constrained);
            let scope = self.scopes.last().expect("a scope").pairs.clone();
            self.groups.push(Group {
                quant,
                members,
                constrained,
                scope,
                keys: Vec::new(),
                found: HashSet::default(),
                next: 0,
            });
            let body = match b.exprs[e] {
                Expr::Let { body, .. } | Expr::LetRec { body, .. } => body,
                _ => unreachable!("a group is a binding"),
            };
            self.tasks.extend([Task::Next, Task::Visit(body)]);
            return;
        }
        b.push_children(e, &mut self.scratch);
        self.tasks.extend(self.scratch.drain(..).map(Task::Visit));
    }

    /// Schedules the innermost group's next copy; or ends the group, with its keys if it is
    /// the walk's own.
    fn next(&mut self) -> Option<Vec<Key>> {
        let g = self.groups.len() - 1;
        let group = &mut self.groups[g];
        if group.next == group.keys.len() && group.keys.is_empty() && !group.constrained {
            let memo = &mut self.scopes.last_mut().expect("a scope").memo;
            let key: Key = group.quant.iter().map(|&q| self.types.close(q, memo)).collect();
            group.keys.push(key);
        }
        if group.next == group.keys.len() {
            let group = self.groups.pop().expect("the group");
            for (v, _) in &group.members {
                self.member.remove(v);
            }
            return (g == 0).then_some(group.keys);
        }
        let key = &group.keys[group.next];
        group.next += 1;
        let mut pairs = group.scope.clone();
        pairs.extend(group.quant.iter().copied().zip(key.iter().copied()));
        self.tasks.extend([Task::Next, Task::Leave]);
        self.tasks.extend(group.members.iter().rev().map(|&(_, value)| Task::Visit(value)));
        self.tasks.push(Task::Enter(pairs));
        None
    }
}
