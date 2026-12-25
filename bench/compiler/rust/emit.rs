use crate::syntax::{Expr, Function, Node::*, Op};

pub fn fold(expr: &mut Expr<'_>) {
    match &mut expr.node {
        Binary(op, left, right) => {
            fold(left);
            fold(right);
            expr.node = match (*op, &left.node, &right.node) {
                (Op::Add, Int(a), Int(b)) => Int(a.wrapping_add(*b)),
                (Op::Sub, Int(a), Int(b)) => Int(a.wrapping_sub(*b)),
                (Op::Mul, Int(a), Int(b)) => Int(a.wrapping_mul(*b)),
                (Op::Lt, Int(a), Int(b)) => Bool(a < b),
                (Op::Cat, Str(a), Str(b)) => Str(format!("{a}{b}").into()),
                _ => return,
            };
        }
        List(items) => {
            for item in items {
                fold(item);
            }
        }
        Let(_, value, body) => {
            fold(value);
            fold(body);
        }
        If(test, yes, _, no) => {
            fold(test);
            fold(yes);
            fold(no);
            if let Bool(condition) = test.node {
                let selected = if condition { yes } else { no };
                expr.pos = selected.pos;
                expr.node = std::mem::replace(&mut selected.node, Bool(false));
            }
        }
        _ => {}
    }
}

pub fn emit(functions: &[Function<'_>]) -> String {
    use std::fmt::Write;
    let mut code = String::new();
    for function in functions {
        writeln!(code, "fn {}", function.name).unwrap();
        write_expr(&function.body, &mut code);
        code.push_str("end\n");
    }
    code
}

fn write_expr(expr: &Expr<'_>, code: &mut String) {
    use std::fmt::Write;
    match &expr.node {
        Int(n) => writeln!(code, "int {n}").unwrap(),
        Str(s) => writeln!(code, "str \"{s}\"").unwrap(),
        Bool(b) => writeln!(code, "{b}").unwrap(),
        Local(depth) => writeln!(code, "load {depth}").unwrap(),
        Global(name) => writeln!(code, "global {name}").unwrap(),
        Name(_) => unreachable!(),
        Binary(op, left, right) => {
            write_expr(left, code);
            write_expr(right, code);
            code.push_str(match op {
                Op::Add => "add\n",
                Op::Sub => "sub\n",
                Op::Mul => "mul\n",
                Op::Lt => "lt\n",
                Op::Cat => "cat\n",
                Op::Cons => "cons\n",
                Op::Call => "call\n",
            });
        }
        List(items) => {
            for item in items {
                write_expr(item, code);
            }
            writeln!(code, "list {}", items.len()).unwrap();
        }
        Let(_, value, body) => {
            write_expr(value, code);
            code.push_str("bind\n");
            write_expr(body, code);
            code.push_str("unbind\n");
        }
        If(test, yes, _, no) => {
            write_expr(test, code);
            code.push_str("if\n");
            write_expr(yes, code);
            code.push_str("else\n");
            write_expr(no, code);
            code.push_str("fi\n");
        }
    }
}
