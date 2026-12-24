package main

type typ struct {
	kind        string
	id          int
	left, right *typ
}

var (
	intType  = &typ{kind: "int"}
	boolType = &typ{kind: "bool"}
	strType  = &typ{kind: "str"}
)

func arrow(from, to *typ) *typ {
	return &typ{kind: "arrow", left: from, right: to}
}

func list(item *typ) *typ {
	return &typ{kind: "list", left: item}
}

type inference struct {
	substitutions []*typ
	locals        []*typ
	globals       map[string]*typ
	signature     *typ
}

func check(functions []function) {
	globals := make(map[string]*typ)
	for _, fn := range functions {
		in := inference{globals: globals}
		argument, result := in.fresh(), in.fresh()
		in.signature = arrow(argument, result)
		in.locals = append(in.locals, argument)
		globals[fn.name] = in.signature
		body := in.infer(fn.body)
		in.unify(body, result, fn.pos)
		globals[fn.name] = in.generalize(in.signature, nil)
	}
}

func (in *inference) fresh() *typ {
	id := len(in.substitutions)
	in.substitutions = append(in.substitutions, nil)
	return &typ{kind: "var", id: id}
}

func (in *inference) prune(t *typ) *typ {
	for t.kind == "var" && in.substitutions[t.id] != nil {
		t = in.substitutions[t.id]
	}
	return t
}

func (in *inference) occurs(id int, t *typ) bool {
	t = in.prune(t)
	switch t.kind {
	case "var":
		return t.id == id
	case "list":
		return in.occurs(id, t.left)
	case "arrow":
		return in.occurs(id, t.left) || in.occurs(id, t.right)
	default:
		return false
	}
}

func (in *inference) unify(a, b *typ, pos position) {
	a, b = in.prune(a), in.prune(b)
	if a == b {
		return
	}
	if b.kind == "var" {
		a, b = b, a
	}
	if a.kind == "var" {
		if in.occurs(a.id, b) {
			panic(diagnostic{pos, "infinite type"})
		}
		in.substitutions[a.id] = b
		return
	}
	if a.kind != b.kind {
		panic(diagnostic{pos, "type mismatch"})
	}
	if a.kind == "list" || a.kind == "arrow" {
		in.unify(a.left, b.left, pos)
	}
	if a.kind == "arrow" {
		in.unify(a.right, b.right, pos)
	}
}

func (in *inference) free(t *typ, vars map[int]bool) {
	t = in.prune(t)
	switch t.kind {
	case "var":
		vars[t.id] = true
	case "list":
		in.free(t.left, vars)
	case "arrow":
		in.free(t.left, vars)
		in.free(t.right, vars)
	}
}

func (in *inference) generalize(t *typ, bound map[int]bool) *typ {
	t = in.prune(t)
	switch t.kind {
	case "var":
		if !bound[t.id] {
			return &typ{kind: "generic", id: t.id}
		}
	case "list":
		return list(in.generalize(t.left, bound))
	case "arrow":
		return arrow(in.generalize(t.left, bound), in.generalize(t.right, bound))
	}
	return t
}

func (in *inference) instantiate(t *typ, fresh map[int]*typ) *typ {
	switch t.kind {
	case "generic":
		if fresh[t.id] == nil {
			fresh[t.id] = in.fresh()
		}
		return fresh[t.id]
	case "list":
		return list(in.instantiate(t.left, fresh))
	case "arrow":
		return arrow(in.instantiate(t.left, fresh), in.instantiate(t.right, fresh))
	default:
		return t
	}
}

func (in *inference) infer(e *expr) *typ {
	switch e.kind {
	case "integer":
		return intType
	case "string":
		return strType
	case "true", "false":
		return boolType
	case "local":
		scheme := in.locals[len(in.locals)-1-int(e.number)]
		return in.instantiate(scheme, make(map[int]*typ))
	case "global":
		return in.instantiate(in.globals[e.text], make(map[int]*typ))
	case "list":
		common := in.fresh()
		for _, child := range e.children {
			in.unify(in.infer(child), common, child.pos)
		}
		return list(common)
	case "let":
		value := in.infer(e.children[0])
		bound := make(map[int]bool)
		in.free(in.signature, bound)
		in.locals = append(in.locals, in.generalize(value, bound))
		body := in.infer(e.children[1])
		in.locals = in.locals[:len(in.locals)-1]
		return body
	case "if":
		in.unify(in.infer(e.children[0]), boolType, e.pos)
		yes := in.infer(e.children[1])
		no := in.infer(e.children[2])
		in.unify(yes, no, e.other)
		return yes
	}
	left := in.infer(e.children[0])
	right := in.infer(e.children[1])
	switch e.kind {
	case "call":
		result := in.fresh()
		in.unify(left, arrow(right, result), e.pos)
		return result
	case "::":
		in.unify(right, list(left), e.pos)
		return right
	default:
		operand := intType
		if e.kind == "++" {
			operand = strType
		}
		in.unify(left, operand, e.pos)
		in.unify(right, operand, e.pos)
		if e.kind == "<" {
			return boolType
		}
		return operand
	}
}
