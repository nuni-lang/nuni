-- elmx-test: grammar.expr.operator
-- expect: reject syntax
module Main exposing (..)

-- As found by a mutant of terezka/elm-diff (`|.` swapped to `.|`).


f a b =
    a
        .| b
