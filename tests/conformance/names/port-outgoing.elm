-- elmx-test: names.port
-- expect: accept
-- expect-type: out : { extra : elm/core:Maybe.Maybe (elm/core:Basics.Int, elm/core:Basics.Float), name : elm/core:String.String, tags : elm/core:List.List elm/core:String.String } -> elm/core:Platform.Cmd.Cmd t0
port module Main exposing (..)


port out : { name : String, tags : List String, extra : Maybe ( Int, Float ) } -> Cmd msg
