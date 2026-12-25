-- elmx-test: lex.comment.nested
-- expect: accept
-- expect-type: x : t0
-- expect-resolved: x = ;
module Main exposing (..)

{- outer {- inner -} still the outer comment -}


x =
    1
