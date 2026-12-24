package main

import (
	"strconv"
	"strings"
)

func fold(e *expr) {
	for _, child := range e.children {
		fold(child)
	}
	switch e.kind {
	case "if":
		switch e.children[0].kind {
		case "true":
			*e = *e.children[1]
		case "false":
			*e = *e.children[2]
		}
	case "++":
		a, b := e.children[0], e.children[1]
		if a.kind == "string" && b.kind == "string" {
			*e = expr{kind: "string", text: a.text + b.text, pos: e.pos}
		}
	case "+", "-", "*", "<":
		a, b := e.children[0], e.children[1]
		if a.kind != "integer" || b.kind != "integer" {
			return
		}
		result := expr{kind: "integer", pos: e.pos}
		switch e.kind {
		case "+":
			result.number = a.number + b.number
		case "-":
			result.number = a.number - b.number
		case "*":
			result.number = a.number * b.number
		case "<":
			result.kind = strconv.FormatBool(a.number < b.number)
		}
		*e = result
	}
}

func emit(functions []function) string {
	var code strings.Builder
	for _, fn := range functions {
		code.WriteString("fn " + fn.name + "\n")
		fn.body.write(&code)
		code.WriteString("end\n")
	}
	return code.String()
}

var instructions = map[string]string{
	"+": "add\n", "-": "sub\n", "*": "mul\n", "<": "lt\n",
	"++": "cat\n", "::": "cons\n", "call": "call\n",
}

func (e *expr) write(code *strings.Builder) {
	switch e.kind {
	case "integer":
		code.WriteString("int " + strconv.FormatInt(e.number, 10) + "\n")
	case "string":
		code.WriteString("str \"" + e.text + "\"\n")
	case "true", "false":
		code.WriteString(e.kind + "\n")
	case "local":
		code.WriteString("load " + strconv.FormatInt(e.number, 10) + "\n")
	case "global":
		code.WriteString("global " + e.text + "\n")
	case "let":
		e.children[0].write(code)
		code.WriteString("bind\n")
		e.children[1].write(code)
		code.WriteString("unbind\n")
	case "if":
		e.children[0].write(code)
		code.WriteString("if\n")
		e.children[1].write(code)
		code.WriteString("else\n")
		e.children[2].write(code)
		code.WriteString("fi\n")
	case "list":
		for _, item := range e.children {
			item.write(code)
		}
		code.WriteString("list " + strconv.Itoa(len(e.children)) + "\n")
	default:
		e.children[0].write(code)
		e.children[1].write(code)
		code.WriteString(instructions[e.kind])
	}
}
