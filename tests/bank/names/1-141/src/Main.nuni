-- expect: reject names
-- expect-region: 26:47-26:53
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            A.a1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1) + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + B.common + (m0 1) + A.nope) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a2
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            B.common + (m0 1) + B.b5
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
