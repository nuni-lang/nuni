-- nuni-test: lex.whitespace.tab-forbidden
-- expect: accept
-- expect-type: x : elm/core:String.String
module Main exposing (..)


x =
    "a	tab"
