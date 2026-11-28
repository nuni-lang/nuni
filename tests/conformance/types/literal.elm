-- nuni-test: types.literal
-- expect: accept
-- expect-type: c : elm/core:Char.Char
-- expect-type: f : elm/core:Basics.Float
-- expect-type: i : number0
-- expect-type: n : elm/core:Basics.Float
-- expect-type: s : elm/core:String.String
-- expect-type: u : ()
-- expect-resolved: c = ;
-- expect-resolved: f = ;
-- expect-resolved: i = ;
-- expect-resolved: n = app:Main.f,app:Main.i,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: s = ;
-- expect-resolved: u = ;
module Main exposing (..)


i =
    1


f =
    1.5


s =
    "s"


c =
    'c'


u =
    ()


n =
    i + f
