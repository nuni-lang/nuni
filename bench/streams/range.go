package main

import "fmt"

func main() {
	var total int64
	for i := int64(1); i <= 100000000; i++ {
		y := i*3 + 1
		if y%2 == 0 {
			total += y
		}
	}
	fmt.Println(total)
}
