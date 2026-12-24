-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common + A.a1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.common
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
            Bee.b2 + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m1 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a3 + Bee.common
    in
    y10 + x9
