-- expect: reject names
-- expect-region: 13:30-13:36
module Main exposing (..)

import A exposing (a2, a4, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + A.a1 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b1 + b2 + A.nope) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a4 + a2) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            b2 + A.a4 + B.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
