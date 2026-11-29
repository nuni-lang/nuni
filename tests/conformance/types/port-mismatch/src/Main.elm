-- nuni-test: types.port
-- expect: reject types
-- expect-region: 12:9-12:10
port module Main exposing (..)


port out : String -> Cmd msg


port inc : (Int -> msg) -> Sub msg


send : Cmd msg
send =
    out 1


listen =
    inc (\n -> n)
