-- elmx-test: lex.string.escape
-- expect: reject syntax
-- expect-region: 5:6-5:8
module Main exposing (..)


s =
    "\q"
