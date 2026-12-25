-- expect: reject names
-- expect-region: 21:6-21:10
module Main exposing (..)

import A exposing (a1, a2, a3, a5, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b1 + a2 + B.b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + b1) x3


m2 : Nope -> Int
m2 x5 =
    let
        y6 =
            A.a1 + a1 + A.a5
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
