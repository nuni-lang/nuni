-- nuni-test: types.let
-- ledger: ill-typed-recursive-group
-- expect: reject types
module Main exposing (..)


type Nested
    = Nested { children : List Nested }


type Outcome d
    = Made d
    | NoneFound


f child past =
    case g child of
        NoneFound ->
            child :: past

        Made newChild ->
            newChild :: past


g (Nested d) =
    Made (f (Nested d) [])
