-- nuni-test: names.port
-- expect: reject names
port module Main exposing (..)


port out : (Int -> Int) -> Cmd msg
