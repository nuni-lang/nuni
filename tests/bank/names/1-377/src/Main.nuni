-- expect: reject names
-- expect-region: 15:6-15:10
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + A.a1 + Bee.b4
    in
    y2 + x1


m1 : Nope -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b3 + A.a2 + A.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2 + Bee.b1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.common + A.common + (m0 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b5 + Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
