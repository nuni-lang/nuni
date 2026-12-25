package main

import (
	"fmt"
	"io"
	"os"
	"strings"
	"sync"
)

type diagnostic struct {
	pos     position
	message string
}

func compile(file string, shared map[string]*typ) string {
	names, source, ok := strings.Cut(file, "\t")
	if !ok {
		panic("missing imports")
	}
	program := parse(lex(source))
	visible := make(map[string]bool)
	imports := make(map[string]*typ)
	for _, name := range strings.Fields(names) {
		if shared[name] == nil {
			panic(name)
		}
		visible[name] = true
		imports[name] = shared[name]
	}
	resolve(program, visible)
	check(program, imports)
	for _, fn := range program {
		fold(fn.body)
	}
	return emit(program)
}

func main() {
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		panic(err)
	}
	shared := make(map[string]*typ)
	for i := 0; i < 4096; i++ {
		a := &typ{kind: "generic"}
		shared[fmt.Sprint("id", i)] = arrow(a, a)
		shared[fmt.Sprint("wrap", i)] = arrow(a, list(a))
	}
	files := strings.Split(string(input), "\n\n")
	code := make([]string, len(files))
	var group sync.WaitGroup
	for i, file := range files {
		group.Add(1)
		go func() {
			defer group.Done()
			code[i] = compile(file, shared)
		}()
	}
	group.Wait()
	fmt.Print(strings.Join(code, ""))
}
