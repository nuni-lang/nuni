-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B as Bee
import Missing


m0 x1 =
    let
        y2 =
            A.a4 + a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a3 + a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a1 + a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m0 1) + Bee.b2 + (m1 1)) x9
