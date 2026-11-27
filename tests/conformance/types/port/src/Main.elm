-- nuni-test: types.port
-- expect: accept
port module Main exposing (..)


port out : String -> Cmd msg


port inc : (Int -> msg) -> Sub msg


send : Cmd msg
send =
    out "x"


listen =
    inc (\n -> n)
