-- expect: reject types
-- expect-region: 15:13-15:17
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + b2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b2  A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m2 1) + b2 + A.common) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a1
    in
    y10 + x9
