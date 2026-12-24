-- expect: reject types
-- expect-region: 33:22-33:25
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a3) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a2 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a4 + (m0 1) + A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m2 [1]) + a1 + B.common) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a1
    in
    y10 + x9
