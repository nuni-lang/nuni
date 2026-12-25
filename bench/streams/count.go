package main

import (
	"bufio"
	"fmt"
	"os"
	"unicode/utf8"
)

func main() {
	lines := bufio.NewScanner(os.Stdin)
	lines.Buffer(make([]byte, 65536), 1<<20)
	total := 0
	for lines.Scan() {
		total += utf8.RuneCount(lines.Bytes())
	}
	if err := lines.Err(); err != nil {
		panic(err)
	}
	fmt.Println(total)
}
