-- elmx-test: lex.whitespace.tab-forbidden
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
module Main exposing (..)

-- a	tab


x =
    1
