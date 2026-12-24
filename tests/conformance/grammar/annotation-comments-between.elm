-- elmx-test: grammar.decl.annotation
-- expect: accept
-- expect-type: f : elm/core:Basics.Int
-- expect-resolved: f = ;
module Main exposing (..)


f : Int
-- a comment
{- and another -}
f =
    1
