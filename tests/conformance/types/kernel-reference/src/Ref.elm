-- elmx-test: types.kernel
-- expect: accept
-- expect-type: a : elm/core:Basics.Int
-- expect-type: b : elm/core:String.String
-- expect-type: c : (t0, t1)
-- expect-resolved: a = ;
-- expect-resolved: b = ;
-- expect-resolved: c = ;
module Ref exposing (a, b, c)

import Elm.Kernel.Ref


-- A kernel value is unconstrained: one value, three types.
a : Int
a =
    Elm.Kernel.Ref.value


b : String
b =
    Elm.Kernel.Ref.value


c =
    ( Elm.Kernel.Ref.value 1, Elm.Kernel.Ref.value )
