-- nuni-test: types.ctor
-- expect: accept
-- expect-type: x : app:Main.Box number0
-- expect-type: y : app:Main.Box elm/core:Basics.Float
-- expect-resolved: x = app:Main.Box ;
-- expect-resolved: y = app:Main.Box ;
-- regress: M4-CP2-R1-B1
module Main exposing (..)


type Box number
    = Box number


x =
    Box 1


y =
    Box 2.5
