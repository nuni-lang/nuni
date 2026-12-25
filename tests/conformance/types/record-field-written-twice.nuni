-- nuni-test: types.record.annotation
-- expect: accept
-- ledger: extension-field-written-twice
module Main exposing (..)


type U
    = U


type V
    = V


type alias E r =
    { r | x : U }


g : E { x : V } -> U
g e =
    e.x
