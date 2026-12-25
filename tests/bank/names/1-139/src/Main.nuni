-- expect: reject names
-- expect-region: 38:27-38:33
module Main exposing (..)

import A exposing (a4, T(..))
import B exposing (b1)


m0 x1 =
    (\y2 -> y2 + A.common + A.common + B.b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + (m0 1) + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + b1 + A.nope
    in
    y8 + x7
