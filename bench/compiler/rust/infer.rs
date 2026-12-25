use crate::syntax::{Expr, Function, Node, Op, Pos, Result};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone)]
pub enum Type {
    Int,
    Bool,
    Str,
    Var(usize),
    Generic(usize),
    List(Rc<Type>),
    Arrow(Rc<Type>, Rc<Type>),
}

use Type::*;

#[derive(Default)]
struct Infer {
    substitutions: Vec<Option<Type>>,
    locals: Vec<Type>,
}

pub fn check<'a>(functions: &[Function<'a>], mut globals: HashMap<&'a str, Type>) -> Result<()> {
    for function in functions {
        let mut infer = Infer::default();
        let argument = infer.fresh();
        let result = infer.fresh();
        let signature = Arrow(Rc::new(argument.clone()), Rc::new(result.clone()));
        infer.locals.push(argument);
        globals.insert(function.name, signature.clone());
        let body = infer.expr(&function.body, &globals, &signature)?;
        infer.unify(body, result, function.pos)?;
        globals.insert(function.name, infer.generalize(&signature, &HashSet::new()));
    }
    Ok(())
}

impl Infer {
    fn fresh(&mut self) -> Type {
        let id = self.substitutions.len();
        self.substitutions.push(None);
        Var(id)
    }

    fn prune<'a>(&'a self, mut ty: &'a Type) -> &'a Type {
        while let Var(id) = ty {
            match &self.substitutions[*id] {
                Some(next) => ty = next,
                None => break,
            }
        }
        ty
    }

    fn occurs(&self, id: usize, ty: &Type) -> bool {
        match self.prune(ty) {
            Var(other) => id == *other,
            List(item) => self.occurs(id, item),
            Arrow(a, b) => self.occurs(id, a) || self.occurs(id, b),
            _ => false,
        }
    }

    fn unify(&mut self, a: Type, b: Type, pos: Pos) -> Result<()> {
        match (self.prune(&a).clone(), self.prune(&b).clone()) {
            (Int, Int) | (Bool, Bool) | (Str, Str) => Ok(()),
            (Var(i), Var(j)) if i == j => Ok(()),
            (Var(i), ty) | (ty, Var(i)) => {
                if self.occurs(i, &ty) {
                    return Err(pos.error("infinite type"));
                }
                self.substitutions[i] = Some(ty);
                Ok(())
            }
            (List(a), List(b)) => self.unify((*a).clone(), (*b).clone(), pos),
            (Arrow(a, b), Arrow(c, d)) => {
                self.unify((*a).clone(), (*c).clone(), pos)?;
                self.unify((*b).clone(), (*d).clone(), pos)
            }
            _ => Err(pos.error("type mismatch")),
        }
    }

    fn free(&self, ty: &Type, vars: &mut HashSet<usize>) {
        match self.prune(ty) {
            Var(id) => {
                vars.insert(*id);
            }
            List(item) => self.free(item, vars),
            Arrow(a, b) => {
                self.free(a, vars);
                self.free(b, vars);
            }
            _ => {}
        }
    }

    fn generalize(&self, ty: &Type, bound: &HashSet<usize>) -> Type {
        match self.prune(ty) {
            Var(id) if !bound.contains(id) => Generic(*id),
            List(item) => List(Rc::new(self.generalize(item, bound))),
            Arrow(a, b) => {
                Arrow(Rc::new(self.generalize(a, bound)), Rc::new(self.generalize(b, bound)))
            }
            other => other.clone(),
        }
    }

    fn instantiate(&mut self, ty: &Type, fresh: &mut HashMap<usize, Type>) -> Type {
        match ty {
            Generic(id) => fresh.entry(*id).or_insert_with(|| self.fresh()).clone(),
            List(item) => List(Rc::new(self.instantiate(item, fresh))),
            Arrow(a, b) => {
                Arrow(Rc::new(self.instantiate(a, fresh)), Rc::new(self.instantiate(b, fresh)))
            }
            other => other.clone(),
        }
    }

    fn expr(
        &mut self,
        expr: &Expr<'_>,
        globals: &HashMap<&str, Type>,
        signature: &Type,
    ) -> Result<Type> {
        let pos = expr.pos;
        Ok(match &expr.node {
            Node::Int(_) => Int,
            Node::Str(_) => Str,
            Node::Bool(_) => Bool,
            Node::Local(depth) => {
                let scheme = self.locals[self.locals.len() - 1 - depth].clone();
                self.instantiate(&scheme, &mut HashMap::new())
            }
            Node::Global(name) => self.instantiate(&globals[name], &mut HashMap::new()),
            Node::Name(_) => unreachable!(),
            Node::List(items) => {
                let common = self.fresh();
                for item in items {
                    let ty = self.expr(item, globals, signature)?;
                    self.unify(ty, common.clone(), item.pos)?;
                }
                List(Rc::new(common))
            }
            Node::Let(_, value, body) => {
                let ty = self.expr(value, globals, signature)?;
                let mut bound = HashSet::new();
                self.free(signature, &mut bound);
                self.locals.push(self.generalize(&ty, &bound));
                let ty = self.expr(body, globals, signature)?;
                self.locals.pop();
                ty
            }
            Node::If(test, yes, other, no) => {
                let condition = self.expr(test, globals, signature)?;
                self.unify(condition, Bool, pos)?;
                let a = self.expr(yes, globals, signature)?;
                let b = self.expr(no, globals, signature)?;
                self.unify(a.clone(), b, *other)?;
                a
            }
            Node::Binary(op, left, right) => {
                let a = self.expr(left, globals, signature)?;
                let b = self.expr(right, globals, signature)?;
                match op {
                    Op::Call => {
                        let result = self.fresh();
                        self.unify(a, Arrow(Rc::new(b), Rc::new(result.clone())), pos)?;
                        result
                    }
                    Op::Cons => {
                        self.unify(b.clone(), List(Rc::new(a)), pos)?;
                        b
                    }
                    _ => {
                        let operand = if *op == Op::Cat { Str } else { Int };
                        self.unify(a, operand.clone(), pos)?;
                        self.unify(b, operand.clone(), pos)?;
                        if *op == Op::Lt {
                            Bool
                        } else {
                            operand
                        }
                    }
                }
            }
        })
    }
}
