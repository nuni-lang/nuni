-- nuni-test: grammar.decl.annotation
-- expect: accept
module Main exposing (..)


f : Int
-- a comment
{- and another -}
f =
    1
