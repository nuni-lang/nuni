-- nuni-test: main.type
-- expect: reject main
-- expect-region: 9:1-9:5
module Main exposing (..)


type Node a
    = Node a


main : Node ()
main =
    Node ()
