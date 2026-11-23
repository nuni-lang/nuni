-- nuni-test: lex.comment.nested
-- expect: accept
-- expect-type: x : number0
module Main exposing (..)

{- outer {- inner -} still the outer comment -}


x =
    1
