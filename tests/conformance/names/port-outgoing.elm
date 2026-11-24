-- nuni-test: names.port
-- expect: accept
port module Main exposing (..)


port out : { name : String, tags : List String, extra : Maybe ( Int, Float ) } -> Cmd msg
