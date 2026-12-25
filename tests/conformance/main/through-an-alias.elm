-- elmx-test: main.type
-- expect: accept
-- expect-type: main : elm/core:Platform.Program elm/core:Basics.Int () ()
-- expect-resolved: main = elm/core:Platform.Cmd.none,elm/core:Platform.Sub.none,elm/core:Platform.worker ;
module Main exposing (..)


type alias App =
    Program Int () ()


main : App
main =
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
