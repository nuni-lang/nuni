-- nuni-test: types.record.annotation
-- expect: reject types
-- ledger: non-record-extension-crash
module Main exposing (..)


type alias E r =
    { r | x : Int }


f : E Int -> Int
f e =
    0
