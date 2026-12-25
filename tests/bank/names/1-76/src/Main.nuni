-- expect: reject names
-- expect-region: 36:9-36:11
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.common) x3


m2 x5 =
    (\y6 -> y6 + A.a2) x5


m3 x7 =
    let
        y8 =
            B.common + (m1 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        x9 =
            a2 + (m3 1) + (m3 1)
    in
    case T1 of
        T1 ->
            x9

        T2 ->
            x9
