-- nuni-test: names.port
-- expect: reject names
port module Main exposing (..)


type alias Named r =
    { r | name : String }


port out : Named { age : Int } -> Cmd msg
