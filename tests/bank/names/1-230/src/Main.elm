-- expect: reject names
-- expect-region: 10:31-10:33
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + a2 + zz
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            A.a1 + Bee.b2
    in
    y10 + x9
