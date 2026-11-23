-- nuni-test: grammar.module.header, grammar.decl.type
-- expect: accept
module Main exposing (Shape ( .. ), Size, area)


type Shape
    = Circle Float
    | Square Float


type alias Size =
    { width : Float, height : Float }


area : Shape -> Float
area shape =
    0
