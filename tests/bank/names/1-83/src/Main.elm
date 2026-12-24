-- expect: reject names
-- expect-region: 29:9-29:11
module Main exposing (..)

import A exposing (T(..))
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a2 + B.b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        x5 =
            B.b3 + B.common
    in
    x5 + x5
