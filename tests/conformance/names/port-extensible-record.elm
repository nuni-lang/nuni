-- nuni-test: names.port
-- expect: reject names
-- expect-region: 8:6-8:9
port module Main exposing (..)


type alias Named r =
    { r | name : String }


port out : Named { age : Int } -> Cmd msg
