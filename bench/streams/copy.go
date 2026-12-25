package main

import (
	"io"
	"os"
)

func main() {
	buf := make([]byte, 65536)
	for {
		n, err := os.Stdin.Read(buf)
		if n > 0 {
			if _, e := os.Stdout.Write(buf[:n]); e != nil {
				panic(e)
			}
		}
		if err == io.EOF {
			return
		}
		if err != nil {
			panic(err)
		}
	}
}
