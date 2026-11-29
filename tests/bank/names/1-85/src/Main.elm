-- expect: reject names
-- expect-region: 7:6-7:10
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 : Nope -> Int
m0 x1 =
    (\y2 -> y2 + Bee.common) x1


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
        y6 =
            A.a1 + Bee.b5
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1)
    in
    y8 + x7
