-- expect: reject names
-- expect-region: 31:7-31:9
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    (\y2 -> y2 + B.b2) x1


m1 x3 =
    (\y4 -> y4 + a3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1 + A.a4 + B.b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\x7 -> x7 + a2 + (m2 1) + (m0 1)) x7


m4 x9 =
    let
        y10 =
            (m3 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
