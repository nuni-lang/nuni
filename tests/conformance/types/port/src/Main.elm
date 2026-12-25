-- elmx-test: types.port
-- expect: accept
-- expect-type: inc : (elm/core:Basics.Int -> t0) -> elm/core:Platform.Sub.Sub t0
-- expect-type: listen : elm/core:Platform.Sub.Sub elm/core:Basics.Int
-- expect-type: out : elm/core:String.String -> elm/core:Platform.Cmd.Cmd t0
-- expect-type: send : elm/core:Platform.Cmd.Cmd t0
-- expect-resolved: listen = app:Main.inc ;
-- expect-resolved: send = app:Main.out ;
port module Main exposing (..)


port out : String -> Cmd msg


port inc : (Int -> msg) -> Sub msg


send : Cmd msg
send =
    out "x"


listen =
    inc (\n -> n)
