-- elmx-test: lex.string.escape
-- expect: reject syntax
module Main exposing (..)


s =
    "\u{110000}"
