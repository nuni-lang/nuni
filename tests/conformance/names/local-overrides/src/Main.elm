-- nuni-test: names.import.ambiguous
-- expect: accept
-- expect-type: x : number0
-- expect-type: y : app:Main.T -> elm/core:Basics.Int
-- expect-resolved: x = ;
-- expect-resolved: y = app:Main.x ;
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
