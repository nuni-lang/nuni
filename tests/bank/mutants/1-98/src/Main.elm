-- expect: reject types
-- expect-region: 28:22-28:25
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a1 + B.b2 + B.b2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.common + (m0 1) + A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 [1]) + B.b4 + A.a1) x5
