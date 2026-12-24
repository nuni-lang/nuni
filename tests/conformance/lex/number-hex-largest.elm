-- elmx-test: lex.number.form
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
-- regress: 4ad9d25
module Main exposing (..)


x =
    0x7FFFFFFFFFFFFFFF
