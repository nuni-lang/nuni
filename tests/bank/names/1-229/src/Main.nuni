-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,app:B.b2,app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: m1 = app:A.a1,app:B.b4,elm/core:Basics.add ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: m2 = app:Main.m0,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            B.common + B.b2 + a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            a1 + b4
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m1 1)) x5
