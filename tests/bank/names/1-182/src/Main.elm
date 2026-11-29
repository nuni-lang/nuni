-- expect: reject names
-- expect-region: 30:7-30:9
module Main exposing (..)

import A exposing (a2, a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3 + a3 + A.a4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a3 + Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\x5 -> x5 + A.a1 + Bee.b3) x5


m3 x7 =
    (\y8 -> y8 + Bee.b3 + A.a3) x7


m4 x9 =
    let
        y10 =
            Bee.b1 + a3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
