-- elmx-test: types.effects
-- expect: reject types
-- ledger: effect-map-monomorphic-crash
-- regress: M4-CP5-R1-B2
effect module Fx where { command = MyCmd } exposing (..)

import Elm.Kernel.Fx


type MyCmd msg
    = Send msg


type alias State =
    ()


init : Platform.Task Never State
init =
    Elm.Kernel.Fx.init


onEffects : Platform.Router msg Never -> List (MyCmd msg) -> State -> Platform.Task Never State
onEffects router cmds state =
    Elm.Kernel.Fx.onEffects


onSelfMsg : Platform.Router msg Never -> Never -> State -> Platform.Task Never State
onSelfMsg router self state =
    Elm.Kernel.Fx.onSelfMsg


cmdMap : (Int -> Int) -> MyCmd Int -> MyCmd Int
cmdMap f (Send a) =
    Send (f a)


send : msg -> Cmd msg
send m =
    command (Send m)
