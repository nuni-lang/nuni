-- expect: reject syntax
-- expect-region: 1:23-1:24
module Main exposing (.).

import A exposing (a1, a2, a3, a5, T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b3) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b3 + (m0 1) + A.a5
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
