use std::borrow::Cow;
use std::collections::HashSet;
use std::str::Chars;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy)]
pub struct Pos {
    line: usize,
    column: usize,
}

impl Pos {
    pub fn error(self, message: &str) -> String {
        format!("{}:{}: {message}", self.line, self.column)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Lt,
    Cat,
    Cons,
    Call,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fun,
    Let,
    In,
    If,
    Then,
    Else,
    True,
    False,
    Name,
    Int(i64),
    Str,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Equal,
    Semi,
    Op(Op),
    Eof,
}

#[derive(Clone, Copy)]
pub struct Token<'a> {
    kind: Kind,
    text: &'a str,
    pos: Pos,
}

struct Lexer<'a> {
    chars: Chars<'a>,
    pos: Pos,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.clone().next()
    }

    fn advance(&mut self) {
        if self.chars.next() == Some('\n') {
            self.pos.line += 1;
            self.pos.column = 1;
        } else {
            self.pos.column += 1;
        }
    }

    fn take(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.advance();
            true
        } else {
            false
        }
    }
}

pub fn lex(input: &str) -> Result<Vec<Token<'_>>> {
    use Kind::*;
    let mut lexer = Lexer { chars: input.chars(), pos: Pos { line: 1, column: 1 } };
    let mut tokens = Vec::new();
    while let Some(ch) = lexer.peek() {
        let pos = lexer.pos;
        let rest = lexer.chars.as_str();
        lexer.advance();
        let kind = match ch {
            ' ' | '\t' | '\r' | '\n' => continue,
            '#' => {
                while !matches!(lexer.peek(), None | Some('\n')) {
                    lexer.advance();
                }
                continue;
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                while lexer.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                    lexer.advance();
                }
                match &rest[..rest.len() - lexer.chars.as_str().len()] {
                    "fun" => Fun,
                    "let" => Let,
                    "in" => In,
                    "if" => If,
                    "then" => Then,
                    "else" => Else,
                    "true" => True,
                    "false" => False,
                    _ => Name,
                }
            }
            '0'..='9' => {
                let mut n = ch as i64 - '0' as i64;
                while let Some(c @ '0'..='9') = lexer.peek() {
                    n = n * 10 + (c as i64 - '0' as i64);
                    if n > i32::MAX as i64 {
                        return Err(pos.error("integer too large"));
                    }
                    lexer.advance();
                }
                Int(n)
            }
            '"' => {
                loop {
                    match lexer.peek() {
                        None | Some('\n' | '\r') => return Err(pos.error("unterminated string")),
                        Some('\\') => return Err(lexer.pos.error("unsupported escape")),
                        Some('"') => {
                            lexer.advance();
                            break;
                        }
                        _ => lexer.advance(),
                    }
                }
                Str
            }
            '(' => LParen,
            ')' => RParen,
            '[' => LBracket,
            ']' => RBracket,
            ',' => Comma,
            '=' => Equal,
            ';' => Semi,
            '+' if lexer.take('+') => Op(self::Op::Cat),
            '+' => Op(self::Op::Add),
            '-' => Op(self::Op::Sub),
            '*' => Op(self::Op::Mul),
            '<' => Op(self::Op::Lt),
            ':' if lexer.take(':') => Op(self::Op::Cons),
            _ => return Err(pos.error("unexpected character")),
        };
        let text = &rest[..rest.len() - lexer.chars.as_str().len()];
        tokens.push(Token { kind, text, pos });
    }
    tokens.push(Token { kind: Eof, text: "", pos: lexer.pos });
    Ok(tokens)
}

pub struct Function<'a> {
    pub name: &'a str,
    pub pos: Pos,
    argument: &'a str,
    pub body: Expr<'a>,
}

pub struct Expr<'a> {
    pub pos: Pos,
    pub node: Node<'a>,
}

pub enum Node<'a> {
    Int(i64),
    Str(Cow<'a, str>),
    Bool(bool),
    Name(&'a str),
    Local(usize),
    Global(&'a str),
    Binary(Op, Box<Expr<'a>>, Box<Expr<'a>>),
    List(Vec<Expr<'a>>),
    Let(&'a str, Box<Expr<'a>>, Box<Expr<'a>>),
    If(Box<Expr<'a>>, Box<Expr<'a>>, Pos, Box<Expr<'a>>),
}

struct Parser<'t, 'a> {
    tokens: &'t [Token<'a>],
    index: usize,
}

pub fn parse<'a>(tokens: &[Token<'a>]) -> Result<Vec<Function<'a>>> {
    let mut parser = Parser { tokens, index: 0 };
    let mut functions = Vec::new();
    while parser.peek().kind != Kind::Eof {
        parser.expect(Kind::Fun, "fun")?;
        let name = parser.expect(Kind::Name, "name")?;
        parser.expect(Kind::LParen, "(")?;
        let argument = parser.expect(Kind::Name, "name")?.text;
        parser.expect(Kind::RParen, ")")?;
        parser.expect(Kind::Equal, "=")?;
        let body = parser.expr()?;
        parser.expect(Kind::Semi, ";")?;
        functions.push(Function { name: name.text, pos: name.pos, argument, body });
    }
    Ok(functions)
}

impl<'a> Parser<'_, 'a> {
    fn peek(&self) -> Token<'a> {
        self.tokens[self.index]
    }

    fn advance(&mut self) -> Token<'a> {
        let token = self.peek();
        self.index += 1;
        token
    }

    fn expect(&mut self, kind: Kind, spelling: &str) -> Result<Token<'a>> {
        if self.peek().kind == kind {
            Ok(self.advance())
        } else {
            Err(self.peek().pos.error(&format!("expected {spelling}")))
        }
    }

    fn expr(&mut self) -> Result<Expr<'a>> {
        let token = self.peek();
        let node = match token.kind {
            Kind::Let => {
                self.advance();
                let name = self.expect(Kind::Name, "name")?.text;
                self.expect(Kind::Equal, "=")?;
                let value = self.expr()?;
                self.expect(Kind::In, "in")?;
                Node::Let(name, Box::new(value), Box::new(self.expr()?))
            }
            Kind::If => {
                self.advance();
                let test = self.expr()?;
                self.expect(Kind::Then, "then")?;
                let yes = self.expr()?;
                let other = self.expect(Kind::Else, "else")?.pos;
                Node::If(Box::new(test), Box::new(yes), other, Box::new(self.expr()?))
            }
            _ => return self.binary(1),
        };
        Ok(Expr { pos: token.pos, node })
    }

    fn binary(&mut self, min: u8) -> Result<Expr<'a>> {
        let mut left = self.atom()?;
        loop {
            let token = self.peek();
            let (op, precedence) = match token.kind {
                Kind::Op(Op::Cons) => (Op::Cons, 1),
                Kind::Op(Op::Lt) => (Op::Lt, 2),
                Kind::Op(op @ (Op::Add | Op::Sub | Op::Cat)) => (op, 3),
                Kind::Op(Op::Mul) => (Op::Mul, 4),
                Kind::LParen => (Op::Call, 5),
                _ => break,
            };
            if precedence < min {
                break;
            }
            self.advance();
            let right = match op {
                Op::Call => {
                    let arg = self.expr()?;
                    self.expect(Kind::RParen, ")")?;
                    arg
                }
                Op::Cons => self.binary(precedence)?,
                _ => self.binary(precedence + 1)?,
            };
            left = Expr { pos: token.pos, node: Node::Binary(op, Box::new(left), Box::new(right)) };
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<Expr<'a>> {
        let token = self.advance();
        let node = match token.kind {
            Kind::Name => Node::Name(token.text),
            Kind::Int(n) => Node::Int(n),
            Kind::Str => Node::Str(token.text[1..token.text.len() - 1].into()),
            Kind::True | Kind::False => Node::Bool(token.kind == Kind::True),
            Kind::LParen => {
                let inner = self.expr()?;
                self.expect(Kind::RParen, ")")?;
                return Ok(inner);
            }
            Kind::LBracket => {
                let mut items = Vec::new();
                if self.peek().kind != Kind::RBracket {
                    loop {
                        items.push(self.expr()?);
                        if self.peek().kind != Kind::Comma {
                            break;
                        }
                        self.advance();
                    }
                }
                self.expect(Kind::RBracket, "]")?;
                Node::List(items)
            }
            _ => return Err(token.pos.error("expected expression")),
        };
        Ok(Expr { pos: token.pos, node })
    }
}

pub fn resolve<'a>(functions: &mut [Function<'a>]) -> Result<()> {
    let mut globals = HashSet::new();
    for function in functions {
        if !globals.insert(function.name) {
            return Err(function.pos.error(&format!("duplicate function {}", function.name)));
        }
        function.body.resolve(&globals, &mut vec![function.argument])?;
    }
    Ok(())
}

impl<'a> Expr<'a> {
    fn resolve(&mut self, globals: &HashSet<&str>, locals: &mut Vec<&'a str>) -> Result<()> {
        match &mut self.node {
            Node::Name(name) => {
                self.node =
                    if let Some(depth) = locals.iter().rev().position(|local| *local == *name) {
                        Node::Local(depth)
                    } else if globals.contains(*name) {
                        Node::Global(*name)
                    } else {
                        return Err(self.pos.error(&format!("unknown name {name}")));
                    };
            }
            Node::Binary(_, left, right) => {
                left.resolve(globals, locals)?;
                right.resolve(globals, locals)?;
            }
            Node::List(items) => {
                for item in items {
                    item.resolve(globals, locals)?;
                }
            }
            Node::Let(name, value, body) => {
                value.resolve(globals, locals)?;
                locals.push(*name);
                body.resolve(globals, locals)?;
                locals.pop();
            }
            Node::If(test, yes, _, no) => {
                test.resolve(globals, locals)?;
                yes.resolve(globals, locals)?;
                no.resolve(globals, locals)?;
            }
            _ => {}
        }
        Ok(())
    }
}
