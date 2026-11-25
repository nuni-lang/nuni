-- nuni-test: types.kernel
-- expect: accept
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
