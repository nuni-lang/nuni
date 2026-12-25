-- elmx-test: main.recursive
-- expect: reject main
-- expect-region: 5:1-5:5
module Main exposing (..)


main : Program () () ()
main =
    worker ()


worker : () -> Program () () ()
worker _ =
    let
        _ =
            main
    in
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
