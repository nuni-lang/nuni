-- expect: reject names
-- expect-region: 9:43-9:49
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a2 + Bee.b3 + Bee.b3 + A.nope) x1


m1 x3 =
    let
        y4 =
            (m0 1)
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
            Bee.b4 + A.a1 + A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
