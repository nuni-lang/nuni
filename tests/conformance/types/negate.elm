-- nuni-test: types.negate
-- expect: accept
-- expect-type: f : number0 -> number0
-- expect-type: g : elm/core:Basics.Float -> elm/core:Basics.Float
-- expect-resolved: f = elm/core:Basics.negate ; elm/core:Basics.negate(_)
-- expect-resolved: g = elm/core:Basics.negate ; elm/core:Basics.negate(_)
module Main exposing (..)


f x =
    -x


g : Float -> Float
g y =
    -y
