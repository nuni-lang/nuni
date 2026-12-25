package main

import (
	"fmt"
	"io"
	"os"
	"strings"
)

const scale = 4000

func source() string {
	var input strings.Builder
	input.WriteString("fun id(x) = x;\nfun choose(x) = if true then x else x;\nfun prev0(n) = [\"start\"];\n")
	for i := 1; i <= scale; i++ {
		fmt.Fprintf(&input, `fun pair%[1]d(x) = [x, choose(x)];
fun prev%[1]d(n) =
  let copy = id in
  let label = copy("row" ++ "%[1]d") in
  let base = copy(%[2]d + 2 * %[3]d) in
  let values = base :: pair%[1]d(n) in
  if n < 1 then label :: prev%[4]d(0) else prev%[1]d(n - 1);
`, i, i%97, i%19, i-1)
	}
	return input.String()
}

type diagnostic struct {
	pos     position
	message string
}

func (d diagnostic) Error() string {
	return fmt.Sprintf("%d:%d: %s", d.pos.line, d.pos.column, d.message)
}

func compile(input string) (code string, err error) {
	defer func() {
		if failure := recover(); failure != nil {
			problem, ok := failure.(diagnostic)
			if !ok {
				panic(failure)
			}
			err = problem
		}
	}()
	program := parse(lex(input))
	resolve(program, make(map[string]bool))
	check(program, make(map[string]*typ))
	for _, fn := range program {
		fold(fn.body)
	}
	return emit(program), nil
}

func main() {
	var mode, input string
	if len(os.Args) > 1 {
		mode = os.Args[1]
	}
	switch mode {
	case "--source":
		fmt.Print(source())
		return
	case "--stdin":
		data, err := io.ReadAll(os.Stdin)
		if err != nil {
			panic(err)
		}
		input = string(data)
	default:
		input = source()
	}
	code, err := compile(input)
	if err != nil {
		fmt.Println(err)
		return
	}
	if mode == "--stdin" || mode == "--emit" {
		fmt.Print(code)
		return
	}
	var hash, length int64
	for _, ch := range code {
		hash = (31*hash + int64(ch)) % 1000000007
		length++
	}
	fmt.Println(hash, length)
}
