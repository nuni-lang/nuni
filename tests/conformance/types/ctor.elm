-- elmx-test: types.ctor
-- expect: accept
-- expect-type: x : app:Main.T number0
-- expect-type: y : app:Main.T elm/core:String.String
-- expect-type: z : (app:Main.T elm/core:String.String, app:Main.T elm/core:Basics.Float)
-- expect-resolved: x = app:Main.T ;
-- expect-resolved: y = app:Main.U ;
-- expect-resolved: z = app:Main.T ;
module Main exposing (..)


type T a
    = T a
    | U


x =
    T 1


y : T String
y =
    U


z =
    ( T "a", T 1.5 )
