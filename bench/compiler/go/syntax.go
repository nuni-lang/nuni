package main

import "unicode/utf8"

type position struct {
	line, column int
}

type token struct {
	kind, text string
	pos        position
	number     int64
}

type lexer struct {
	rest string
	pos  position
}

func (l *lexer) peek() rune {
	ch, _ := utf8.DecodeRuneInString(l.rest)
	return ch
}

func (l *lexer) advance() {
	ch, size := utf8.DecodeRuneInString(l.rest)
	l.rest = l.rest[size:]
	if ch == '\n' {
		l.pos.line++
		l.pos.column = 1
	} else {
		l.pos.column++
	}
}

func (l *lexer) take(ch rune) bool {
	if l.peek() != ch {
		return false
	}
	l.advance()
	return true
}

func letter(ch rune) bool {
	return ch >= 'a' && ch <= 'z' || ch >= 'A' && ch <= 'Z' || ch == '_'
}

func digit(ch rune) bool {
	return ch >= '0' && ch <= '9'
}

func lex(input string) []token {
	l := lexer{input, position{1, 1}}
	var tokens []token
	for len(l.rest) != 0 {
		rest, ch := l.rest, l.peek()
		t := token{pos: l.pos}
		l.advance()
		switch {
		case ch == ' ' || ch == '\n' || ch == '\t' || ch == '\r':
			continue
		case ch == '#':
			for len(l.rest) != 0 && l.peek() != '\n' {
				l.advance()
			}
			continue
		case letter(ch):
			for letter(l.peek()) || digit(l.peek()) {
				l.advance()
			}
			t.kind = "name"
			switch word := rest[:len(rest)-len(l.rest)]; word {
			case "fun", "let", "in", "if", "then", "else", "true", "false":
				t.kind = word
			}
		case digit(ch):
			t.kind = "integer"
			t.number = int64(ch - '0')
			for digit(l.peek()) {
				t.number = 10*t.number + int64(l.peek()-'0')
				if t.number > 2147483647 {
					panic(diagnostic{t.pos, "integer too large"})
				}
				l.advance()
			}
		case ch == '"':
			t.kind = "string"
			for !l.take('"') {
				if len(l.rest) == 0 || l.peek() == '\r' || l.peek() == '\n' {
					panic(diagnostic{t.pos, "unterminated string"})
				}
				if l.peek() == '\\' {
					panic(diagnostic{l.pos, "unsupported escape"})
				}
				l.advance()
			}
		case ch == '+' && l.take('+'):
			t.kind = "++"
		case ch == ':' && l.take(':'):
			t.kind = "::"
		case ch == '(' || ch == ')' || ch == '[' || ch == ']' || ch == ',' ||
			ch == '=' || ch == ';' || ch == '+' || ch == '-' || ch == '*' || ch == '<':
			t.kind = rest[:1]
		default:
			panic(diagnostic{t.pos, "unexpected character"})
		}
		t.text = rest[:len(rest)-len(l.rest)]
		tokens = append(tokens, t)
	}
	return append(tokens, token{kind: "eof", pos: l.pos})
}

type function struct {
	name, argument string
	pos            position
	body           *expr
}

type expr struct {
	kind, text string
	pos, other position
	number     int64
	children   []*expr
}

type parser struct {
	tokens []token
}

func (p *parser) peek() token { return p.tokens[0] }

func (p *parser) advance() token {
	t := p.peek()
	p.tokens = p.tokens[1:]
	return t
}

func (p *parser) expect(kind string) token {
	if p.peek().kind != kind {
		panic(diagnostic{p.peek().pos, "expected " + kind})
	}
	return p.advance()
}

func parse(tokens []token) []function {
	p := parser{tokens}
	var functions []function
	for p.peek().kind != "eof" {
		p.expect("fun")
		name := p.expect("name")
		p.expect("(")
		arg := p.expect("name")
		p.expect(")")
		p.expect("=")
		body := p.expression()
		p.expect(";")
		functions = append(functions, function{name.text, arg.text, name.pos, body})
	}
	return functions
}

func (p *parser) expression() *expr {
	t := p.peek()
	switch t.kind {
	case "let":
		p.advance()
		name := p.expect("name")
		p.expect("=")
		value := p.expression()
		p.expect("in")
		return &expr{kind: "let", text: name.text, pos: t.pos, children: []*expr{value, p.expression()}}
	case "if":
		p.advance()
		test := p.expression()
		p.expect("then")
		yes := p.expression()
		other := p.expect("else")
		return &expr{kind: "if", pos: t.pos, other: other.pos, children: []*expr{test, yes, p.expression()}}
	default:
		return p.binary(1)
	}
}

var precedence = map[string]int{"::": 1, "<": 2, "+": 3, "-": 3, "++": 3, "*": 4, "(": 5}

func (p *parser) binary(min int) *expr {
	left := p.atom()
	for {
		t := p.peek()
		level := precedence[t.kind]
		if level < min {
			return left
		}
		p.advance()
		var right *expr
		switch t.kind {
		case "(":
			t.kind = "call"
			right = p.expression()
			p.expect(")")
		case "::":
			right = p.binary(level)
		default:
			right = p.binary(level + 1)
		}
		left = &expr{kind: t.kind, pos: t.pos, children: []*expr{left, right}}
	}
}

func (p *parser) atom() *expr {
	t := p.advance()
	node := &expr{kind: t.kind, pos: t.pos}
	switch t.kind {
	case "name":
		node.text = t.text
	case "integer":
		node.number = t.number
	case "string":
		node.text = t.text[1 : len(t.text)-1]
	case "true", "false":
	case "(":
		inner := p.expression()
		p.expect(")")
		return inner
	case "[":
		node.kind = "list"
		if p.peek().kind != "]" {
			for {
				node.children = append(node.children, p.expression())
				if p.peek().kind != "," {
					break
				}
				p.advance()
			}
		}
		p.expect("]")
	default:
		panic(diagnostic{t.pos, "expected expression"})
	}
	return node
}

func resolve(functions []function) {
	globals := make(map[string]bool)
	for _, fn := range functions {
		if globals[fn.name] {
			panic(diagnostic{fn.pos, "duplicate function " + fn.name})
		}
		globals[fn.name] = true
		fn.body.resolve(globals, []string{fn.argument})
	}
}

func (e *expr) resolve(globals map[string]bool, locals []string) {
	switch e.kind {
	case "name":
		for i := len(locals) - 1; i >= 0; i-- {
			if locals[i] == e.text {
				e.kind = "local"
				e.number = int64(len(locals) - 1 - i)
				return
			}
		}
		if !globals[e.text] {
			panic(diagnostic{e.pos, "unknown name " + e.text})
		}
		e.kind = "global"
	case "let":
		e.children[0].resolve(globals, locals)
		e.children[1].resolve(globals, append(locals, e.text))
	default:
		for _, child := range e.children {
			child.resolve(globals, locals)
		}
	}
}
