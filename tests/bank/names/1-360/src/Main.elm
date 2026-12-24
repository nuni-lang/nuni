-- expect: reject names
-- expect-region: 48:7-48:9
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b1 + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + b2 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.b1 + A.common + B.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + B.b1) x7


m4 : Int -> Int
m4 x9 =
    (\x9 -> x9 + (m0 1) + a2) x9
