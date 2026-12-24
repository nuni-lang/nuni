-- elmx-test: lex.comment.doc
-- expect: reject syntax
module Main exposing (..)


x =
    {-| no -} 1
