-- nuni-test: grammar.pattern.literal
-- expect: accept
module Main exposing (..)


type Wrap
    = Wrap Int


f ( ) (( a, _ ) as pair) { x, y } =
    a


g (Wrap w) =
    w
