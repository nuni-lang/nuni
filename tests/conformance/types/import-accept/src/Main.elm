-- nuni-test: types.import
-- expect: accept
-- expect-type: a : (number0, elm/core:String.String)
-- expect-type: b : app:Lib.Box elm/core:Char.Char
-- expect-type: c : { x : app:Lib.Box elm/core:Basics.Int, y : elm/core:Basics.Int }
-- expect-type: d : app:Lib.Box elm/core:Basics.Int
-- expect-type: e : elm/core:Char.Char
-- expect-type: f : elm/core:Basics.Int
-- expect-type: g : { x : app:Lib.Box elm/core:Basics.Int, y : elm/core:Basics.Int }
-- expect-type: h : (app:Lib.Box (), app:Lib.Box t0)
-- expect-type: i : elm/core:String.String
-- expect-resolved: a = app:Lib.id ;
-- expect-resolved: b = app:Lib.Box ;
-- expect-resolved: c = app:Lib.Box ;
-- expect-resolved: d = app:Main.c ;
-- expect-resolved: e = app:Main.b ;
-- expect-resolved: f = app:Lib.origin ;
-- expect-resolved: g = app:Lib.Empty,app:Lib.Point ;
-- expect-resolved: h = app:Lib.Box,app:Lib.Empty,app:Lib.pair ;
-- expect-resolved: i = app:Lib.greet ;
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
