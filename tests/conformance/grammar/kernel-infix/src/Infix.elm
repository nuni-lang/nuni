-- nuni-test: grammar.decl.infix
-- expect: accept
module Infix exposing ((|+|), plus)


infix left 6 (|+|) = plus


plus : Int -> Int -> Int
plus a b =
    a
