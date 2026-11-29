-- nuni-test: main.flags
-- expect: accept
-- expect-type: main : elm/core:Platform.Program ({ a : elm/core:Basics.Int, b : elm/core:List.List (elm/core:Maybe.Maybe elm/core:String.String) }, elm/core:Array.Array elm/core:Basics.Float, (elm/core:Basics.Bool, elm/json:Json.Encode.Value, ())) () ()
-- expect-resolved: main = elm/core:Platform.Cmd.none,elm/core:Platform.Sub.none,elm/core:Platform.worker ;
module Main exposing (..)


import Array exposing (Array)
import Json.Encode


main : Program ( { a : Int, b : List (Maybe String) }, Array Float, ( Bool, Json.Encode.Value, () ) ) () ()
main =
    Platform.worker
        { init = \_ -> ( (), Cmd.none )
        , update = \_ m -> ( m, Cmd.none )
        , subscriptions = \_ -> Sub.none
        }
