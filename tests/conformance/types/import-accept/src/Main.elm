-- nuni-test: types.import
-- expect: accept
module Main exposing (..)

import Lib exposing (Box(..), Point, id, pair)


a =
    ( id 1, id "s" )


b =
    Box 'c'


c : Point
c =
    { x = Box 1, y = 2 }


d =
    c.x


e =
    case b of
        Box ch ->
            ch

        Empty ->
            'z'


f =
    Lib.origin.y


g =
    Point Empty 3


h =
    pair (Lib.Box ()) Empty


i =
    Lib.greet { name = "n", age = 1 }
