-- elmx-test: grammar.decl.infix
-- expect: reject syntax
module Main exposing (..)


infix left 6 (|+|) = plus


plus a b =
    a
