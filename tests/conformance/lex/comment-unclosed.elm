-- nuni-test: lex.comment.nested
-- expect: reject syntax
module Main exposing (..)


x =
    1

{- never {- closed -}
