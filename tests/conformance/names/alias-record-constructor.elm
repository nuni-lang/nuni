-- elmx-test: names.decl.alias
-- expect: accept
-- expect-type: origin : { x : elm/core:Basics.Int, y : elm/core:Basics.Int }
-- expect-resolved: origin = app:Main.Point ;
module Main exposing (..)


type alias Point =
    { x : Int, y : Int }


origin =
    Point 0 0
