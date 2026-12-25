-- nuni-test: main.flags
-- expect: reject main
-- expect-region: 5:1-5:5
module Main exposing (..)


main : Program Char () ()
main =
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
