-- expect: accept
-- expect-type: m0 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m1 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: m3 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: m0 = app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: m1 = app:A.a1,app:A.a2,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m2 = app:A.a2,app:B.b3,app:Main.m1,elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(elm/core:Basics.add(_,_),_),_)
-- expect-resolved: m3 = app:B.common,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a2) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a1 + a2 + A.a2) x3


m2 x5 =
    (\y6 -> y6 + A.a2 + (m1 1) + b3) x5


m3 x7 =
    let
        y8 =
            B.common
    in
    y8 + x7
