-- expect: accept
-- expect-type: greet : { t0 | name : elm/core:String.String } -> elm/core:String.String
-- expect-type: id : t0 -> t0
-- expect-type: origin : { x : app:Lib.Box elm/core:Basics.Int, y : elm/core:Basics.Int }
-- expect-type: pair : t0 -> t1 -> (t0, t1)
-- expect-resolved: greet = ;
-- expect-resolved: id = ;
-- expect-resolved: origin = app:Lib.Empty,app:Lib.Point ;
-- expect-resolved: pair = ;
module Lib exposing (..)


type Box a
    = Box a
    | Empty


type alias Point =
    { x : Box Int, y : Int }


type alias Named r =
    { r | name : String }


id : a -> a
id v =
    v


pair : a -> b -> ( a, b )
pair a b =
    ( a, b )


origin : Point
origin =
    Point Empty 0


greet : Named r -> String
greet n =
    n.name
