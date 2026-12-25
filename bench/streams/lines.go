package main
import("bufio";"fmt";"os";"strconv";"strings")
func main(){s:=bufio.NewScanner(os.Stdin);s.Buffer(make([]byte,65536),1<<20);t:=int64(0)
for s.Scan(){p:=strings.Split(s.Text(),",");if len(p)==4&&p[1]=="carol"{v,e:=strconv.ParseInt(p[2],10,64);if e==nil{v*=2;if v>1000{t+=v}}}};fmt.Println(t)}
