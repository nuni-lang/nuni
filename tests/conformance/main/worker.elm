-- elmx-test: main.type, main.flags
-- expect: accept
-- expect-type: main : elm/core:Platform.Program () () ()
-- expect-resolved: main = elm/core:Platform.Cmd.none,elm/core:Platform.Sub.none,elm/core:Platform.worker ;
module Main exposing (..)


main : Program () () ()
main =
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
