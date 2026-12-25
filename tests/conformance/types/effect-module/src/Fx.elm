-- elmx-test: types.effects
-- expect: accept
-- expect-type: cmdMap : (t0 -> t1) -> elm/effect-module-test:Fx.MyCmd t0 -> elm/effect-module-test:Fx.MyCmd t1
-- expect-type: command : elm/effect-module-test:Fx.MyCmd t0 -> elm/core:Platform.Cmd.Cmd t0
-- expect-type: init : elm/core:Platform.Task elm/core:Basics.Never ()
-- expect-type: onEffects : elm/core:Platform.Router t0 elm/core:Basics.Never -> elm/core:List.List (elm/effect-module-test:Fx.MyCmd t0) -> () -> elm/core:Platform.Task elm/core:Basics.Never ()
-- expect-type: onSelfMsg : elm/core:Platform.Router t0 elm/core:Basics.Never -> elm/core:Basics.Never -> () -> elm/core:Platform.Task elm/core:Basics.Never ()
-- expect-type: send : t0 -> elm/core:Platform.Cmd.Cmd t0
-- expect-resolved: cmdMap = elm/effect-module-test:Fx.Send ;
-- expect-resolved: init = ;
-- expect-resolved: onEffects = ;
-- expect-resolved: onSelfMsg = ;
-- expect-resolved: send = elm/effect-module-test:Fx.Send,elm/effect-module-test:Fx.command ;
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


cmdMap : (a -> b) -> MyCmd a -> MyCmd b
cmdMap f (Send a) =
    Send (f a)


send : msg -> Cmd msg
send m =
    command (Send m)
