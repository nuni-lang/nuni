-- elmx-test: main.flags
-- expect: reject main
-- expect-region: 4:1-4:5
module Main exposing (..)


main =
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
