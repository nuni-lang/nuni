-- expect: reject names
-- expect-region: 11:32-11:38
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b2 + a3 + a3 + A.nope
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.common
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b1 + (m2 1)
    in
    y10 + x9
