-- elmx-test: grammar.decl.infix
-- expect: accept
-- expect-type: plus : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: plus = ;
module Infix exposing ((|+|), plus)


infix left 6 (|+|) = plus


plus : Int -> Int -> Int
plus a b =
    a
