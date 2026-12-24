-- elmx-test: lex.number.form
-- expect: reject syntax
-- regress: 4ad9d25
module Main exposing (..)


x =
    0x8000000000000000
