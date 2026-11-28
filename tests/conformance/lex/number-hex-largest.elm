-- nuni-test: lex.number.form
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
module Main exposing (..)


x =
    0x7FFFFFFFFFFFFFFF
