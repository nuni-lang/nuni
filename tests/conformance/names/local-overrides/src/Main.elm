-- nuni-test: names.import.ambiguous
-- expect: accept
module Main exposing (..)

-- The module's own `x` and `T` override the imported ones.
import A exposing (..)
import B exposing (..)


type T
    = TM


x =
    3


y : T -> Int
y t =
    x
