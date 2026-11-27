-- nuni-test: types.record.alias
-- expect: accept
module Main exposing (..)


type alias Box a =
    { value : a, count : Int }


b : Box String
b =
    Box "s" 1


c =
    Box 'c' 2
