//! A box for each syntax node. The parent chooses the break and indentation
//! before each child, the child chooses its own internal breaks.

use nuni_syntax::{Event, SyntaxKind as S, SyntaxTree, TokenKind as T};

#[derive(Clone, Copy)]
pub(super) struct Gap {
    pub lines: usize,
    pub tight: bool,
    pub after_header: bool,
    /// One blank line stays if there is one.
    pub keeps_blank: bool,
    indent: usize,
    // Even a nominal space can break after a comment.
    floor: usize,
}

impl Gap {
    pub fn space(indent: usize) -> Self {
        Self { lines: 0, tight: false, after_header: false, keeps_blank: false, indent, floor: 0 }
    }

    fn line(indent: usize, lines: usize) -> Self {
        Self { lines, ..Self::space(indent) }
    }

    pub fn emit(self, out: &mut Vec<u8>) {
        if out.is_empty() {
            return;
        }
        if self.lines > 0 {
            out.extend(std::iter::repeat_n(b'\n', self.lines));
            out.extend(std::iter::repeat_n(b' ', self.indent.max(self.floor)));
        } else if !self.tight {
            out.push(b' ');
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Node(S),
    Token(T),
    ApplyLeft,
}

struct Frame {
    kind: S,
    start: Gap,
    multi: bool,
    previous: Option<Item>,
    end_line: usize,
    extended: bool,
    split_test: bool,
    continuation: usize,
    /// The least indent of a closing bracket or a comma, which the lines of a `do` may have too.
    closing: usize,
}

use Item::{Node, Token};

impl Frame {
    fn place(&mut self, item: Item, new_line: bool, child_multi: bool) -> Gap {
        let Some(left) = self.previous.replace(item) else {
            // A multiline callee after an operator needs its own starting column.
            if self.kind == S::ECall && child_multi && self.start.lines == 0 {
                self.start = Gap::line((self.start.indent + 1).next_multiple_of(4), 1);
            }
            return self.start;
        };
        let mut gap = self.between(left, item, new_line, child_multi);
        if !matches!(
            (self.kind, left, item),
            (_, Token(T::DocComment), _)
                | (S::ModuleHeader, _, Token(T::DocComment))
                | (S::ValueDecl, Node(S::Annotation), _)
                | (S::EIf, _, Token(T::KwThen | T::KwElse))
                | (S::ELet, _, Token(T::KwIn))
                | (S::ELet, Token(T::KwIn), _)
        ) {
            gap.floor = match item {
                Token(T::Comma | T::RParen | T::RBracket | T::RBrace) => self.closing,
                _ => self.continuation,
            };
        }
        gap
    }

    fn between(&mut self, left: Item, item: Item, new_line: bool, child_multi: bool) -> Gap {
        let base = self.start.indent;
        let nested = (base + 1).next_multiple_of(4);
        let line = Gap::line(base, 1);
        let blank = Gap::line(base, 2);
        let deeper = Gap::line(nested, 1);
        let multi = self.multi;
        match (self.kind, left, item) {
            (S::File, Node(S::ModuleHeader), _) => Gap {
                after_header: true,
                ..Gap::line(0, if item == Node(S::Import) { 2 } else { 3 })
            },
            (S::File, Node(S::Import), Node(S::Import))
            | (S::File, Node(S::InfixDecl), Node(S::InfixDecl)) => line,
            (S::File, _, _) => Gap::line(0, 3),
            (S::ModuleHeader, _, Token(T::DocComment)) => blank,
            (_, Token(T::DocComment), _) | (S::ValueDecl, Node(S::Annotation), _) => line,
            (S::ValueDecl | S::TypeAlias | S::LetDestructure | S::EField, Token(T::Equals), _)
                if multi =>
            {
                deeper
            }
            (S::Annotation | S::PortDecl | S::TField, Token(T::Colon), _) if multi => deeper,
            (S::CustomType, _, Token(T::Equals | T::Bar) | Node(S::Deriving)) if multi => deeper,
            (S::ClassDecl | S::InstanceDecl, _, Node(S::Annotation | S::ValueDecl)) => {
                let method = matches!(left, Node(S::Annotation | S::ValueDecl));
                Gap::line(nested, if method { 2 } else { 1 })
            }
            (S::Annotation, Node(S::Context), _) if multi => deeper,
            (S::EffectManager, _, Token(T::LBrace)) if multi => line,
            (S::CustomType, _, Node(S::Variant)) if multi => Gap::space(nested),
            (
                S::ModuleHeader | S::Import | S::PCtor | S::PAs | S::Variant | S::ECall | S::TCon,
                _,
                _,
            ) if new_line || child_multi => deeper,
            (S::ELet, _, Node(S::ValueDecl | S::LetDestructure)) if multi => {
                Gap::line(nested, if left == Token(T::KwLet) { 1 } else { 2 })
            }
            (S::ELet, _, Token(T::KwIn)) if multi => line,
            (S::ELet, Token(T::KwIn), _) if multi => line,
            (S::EIf, Token(T::KwIf), _) | (S::ECase, Token(T::KwCase), _) => {
                self.split_test = new_line || child_multi;
                if self.split_test { deeper } else { Gap::space(base) }
            }
            (S::EIf, _, Token(T::KwThen)) | (S::ECase, _, Token(T::KwOf)) if self.split_test => {
                line
            }
            (S::EIf, _, Token(T::KwElse)) if multi => blank,
            (S::EIf, Token(T::KwThen | T::KwElse), Node(_)) if multi => deeper,
            (S::ECase, _, Node(S::CaseBranch)) if multi => {
                Gap::line(nested, if left == Token(T::KwOf) { 1 } else { 2 })
            }
            (S::ELambda | S::CaseBranch, Token(T::Gt), _) if multi => deeper,
            (S::EDo, Token(T::KwDo), _) => deeper,
            (S::EDo, ..) => Gap { keeps_blank: true, ..deeper },
            (S::DoBind, Token(T::Minus), _) if multi => deeper,
            (S::DoLet, _, Node(_)) if multi => {
                Gap::line(nested, if left == Token(T::KwLet) { 1 } else { 2 })
            }
            // <| starts an argument. The remaining operators belong to that
            // argument even though the parser leaves the infix chain flat.
            (S::EBinOps, _, Item::ApplyLeft) if multi => Gap::space(base),
            (S::EBinOps, Item::ApplyLeft, _) if multi => {
                self.start.indent = nested;
                deeper
            }
            (S::EBinOps, _, Node(S::Operator)) if multi => deeper,
            (S::EBinOps, Node(S::Operator), Node(kind))
                if (child_multi && !matches!(kind, S::ECall | S::ELambda))
                    || (new_line && kind == S::EParen) =>
            {
                Gap::line(nested + 4, 1)
            }
            (S::EBinOps, Node(S::Operator), _) if multi => Gap::space(nested),
            (S::TArrow, _, Token(T::Minus)) if multi => line,
            (S::TArrow, Token(T::Gt), _) if multi => Gap::space(base + 3),
            (S::PCons, Node(_), Token(T::Colon)) if multi => deeper,
            (S::EParen | S::PParen | S::TParen, _, Node(_)) if multi && !child_multi => deeper,
            (S::EParen | S::PParen | S::TParen | S::ENegate, _, Node(_)) => {
                Gap { tight: true, ..Gap::space(base + 1) }
            }
            (S::ERecordUpdate | S::TRecord, _, Token(T::Bar)) if multi => {
                self.extended = true;
                deeper
            }
            (_, _, Token(T::Comma)) if self.extended => deeper,
            (_, Token(T::Bar | T::Comma), _) if self.extended => Gap::space(nested + 2),
            (_, Token(T::LBracket | T::LBrace | T::Comma), Node(_)) if self.kind != S::Exposing => {
                Gap::space(base + 2)
            }
            (S::ETuple | S::PTuple | S::TTuple, Token(T::LParen), _) => Gap::space(base + 2),
            (S::Exposing, _, Token(T::Comma)) if !new_line => {
                Gap { tight: true, ..Gap::space(base) }
            }
            (_, _, Token(T::Comma | T::RBracket | T::RBrace | T::RParen)) if multi => line,
            _ => Gap { tight: tight(self.kind, left, item, multi), ..Gap::space(base) },
        }
    }
}

fn tight(parent: S, left: Item, right: Item, multi: bool) -> bool {
    if let (Token(a), Token(b)) = (left, right)
        && a.is_op_char()
        && b.is_op_char()
    {
        return true;
    }
    let padded =
        matches!(parent, S::PTuple | S::TTuple | S::ETuple) || parent == S::Exposing && multi;
    match (left, right) {
        (Token(T::LBracket), Token(T::RBracket)) | (Token(T::LBrace), Token(T::RBrace)) => true,
        (Token(T::LParen), _) | (_, Token(T::RParen)) => !padded,
        (_, Token(T::Comma)) | (Token(T::Backslash), _) => true,
        (Token(T::Dot), _) | (_, Token(T::Dot)) => matches!(parent, S::EAccess | S::EAccessor),
        _ => parent == S::ExposedName,
    }
}

/// Direct parts arrive once in source order. Entering the first child
/// passes on the gap before its parent, down to the first token.
pub(super) fn walk(tree: &SyntaxTree, mut emit: impl FnMut(u32, Gap)) {
    let mut line = 0;
    let lines: Vec<_> = tree
        .tokens
        .kind
        .iter()
        .map(|&kind| {
            let at = line;
            // What follows `do` goes on lines of its own, so all around it takes several.
            if matches!(kind, T::Newline | T::KwDo) {
                line += 1;
            }
            at
        })
        .collect();
    let mut frames: Vec<Frame> = Vec::new();
    let mut previous = 0;
    for event in tree.walk() {
        match event {
            Event::Enter(id) => {
                let node = tree.node(id);
                let first =
                    (node.first_token..node.end_token).find(|&i| !tree.token_kind(i).is_trivia());
                let Some(first) = first else { continue };
                let head = tree.first_significant(id).unwrap_or(first);
                let end_line = lines[node.end_token as usize - 1];
                let multi = lines[head as usize] != end_line;
                let mut start = frames.last_mut().map_or(Gap::space(0), |parent| {
                    let starts_line = previous != lines[first as usize];
                    let item = if node.kind == S::Operator
                        && tree.tokens.kind[first as usize..node.end_token as usize]
                            == [T::Lt, T::Bar]
                    {
                        Item::ApplyLeft
                    } else {
                        Node(node.kind)
                    };
                    parent.place(item, starts_line, multi)
                });
                // An inline comment can push `let` past its definitions.
                if multi
                    && start.lines == 0
                    && (node.first_token..first).any(|i| tree.token_kind(i) == T::BlockComment)
                {
                    start.lines = 1;
                }
                // The first token of a block item sets the column. Every
                // descendant inherits its lower bound for continuation lines.
                let continuation = match (frames.last().map(|p| p.kind), node.kind) {
                    (Some(S::File), _)
                    | (Some(S::ClassDecl | S::InstanceDecl), S::Annotation | S::ValueDecl)
                    | (Some(S::ELet | S::DoLet), S::ValueDecl | S::LetDestructure)
                    | (Some(S::EDo), _)
                    | (Some(S::ECase), S::CaseBranch) => start.indent + 4,
                    _ => frames.last().map_or(0, |p| p.continuation),
                };
                let closing = match frames.last() {
                    Some(parent) if parent.kind == S::EDo => start.indent,
                    Some(parent) if parent.continuation == continuation => parent.closing,
                    _ => continuation,
                };
                frames.push(Frame {
                    continuation,
                    closing,
                    kind: node.kind,
                    start,
                    multi,
                    previous: None,
                    end_line,
                    extended: false,
                    split_test: false,
                });
            }
            Event::Exit(id) => {
                if tree.node(id).kind != S::Eof {
                    frames.pop();
                }
            }
            Event::Token(i) if !tree.token_kind(i).is_trivia() => {
                let frame = frames.last_mut().expect("token in a node");
                // An annotation and its definition have independent layout choices.
                if frame.kind == S::ValueDecl && frame.previous == Some(Node(S::Annotation)) {
                    frame.multi = lines[i as usize] != frame.end_line;
                }
                let kind = tree.token_kind(i);
                let mut starts_line = previous != lines[i as usize];
                if frame.kind == S::Exposing && kind == T::Comma {
                    // A group can start on either side of the separator.
                    if let Some(next) =
                        (i + 1..tree.tokens.len() as u32).find(|&j| !tree.token_kind(j).is_trivia())
                    {
                        starts_line |= lines[i as usize] != lines[next as usize];
                    }
                }
                let gap = frame.place(Token(kind), starts_line, false);
                emit(i, gap);
                previous = lines[i as usize];
            }
            _ => {}
        }
    }
    emit(tree.tokens.len() as u32, Gap::line(0, 1));
}
