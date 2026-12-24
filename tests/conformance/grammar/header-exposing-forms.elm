-- elmx-test: grammar.module.header, grammar.decl.type
-- expect: accept
-- expect-type: area : app:Main.Shape -> elm/core:Basics.Float
-- expect-resolved: area = ;
module Main exposing (Shape ( .. ), Size, area)


type Shape
    = Circle Float
    | Square Float


type alias Size =
    { width : Float, height : Float }


area : Shape -> Float
area shape =
    0
