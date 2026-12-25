-- elmx-test: types.effects
-- expect: reject types
-- expect-region: 20:1-20:10
effect module Fx where { command = MyCmd } exposing (..)

import Elm.Kernel.Fx


type MyCmd msg
    = Send msg


type alias State =
    ()


init : Platform.Task Never State
init =
    Elm.Kernel.Fx.init


onEffects : Platform.Router msg Never -> MyCmd msg -> State -> Platform.Task Never State
onEffects router cmds state =
    Elm.Kernel.Fx.onEffects


onSelfMsg : Platform.Router msg Never -> Never -> State -> Platform.Task Never State
onSelfMsg router self state =
    Elm.Kernel.Fx.onSelfMsg


cmdMap : (a -> b) -> MyCmd a -> MyCmd b
cmdMap f (Send a) =
    Send (f a)


send : msg -> Cmd msg
send m =
    command (Send m)
