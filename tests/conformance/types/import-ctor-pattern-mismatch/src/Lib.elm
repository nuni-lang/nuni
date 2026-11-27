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
