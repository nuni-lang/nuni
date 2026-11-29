-- expect: reject patterns
-- expect-region: 44:5-46:15
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a2 + (m0 1) + a2) x3


m2 x5 =
    let
        y6 =
            Bee.b1 + (m1 1) + a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a3
    in
    case T1 of
        T1 ->
            y8
