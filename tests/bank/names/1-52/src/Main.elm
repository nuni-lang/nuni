-- expect: reject names
-- expect-region: 7:6-7:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Nope -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b5 + a1 + a1) x1


m1 x3 =
    let
        y4 =
            a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            Bee.b2 + A.a4 + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            Bee.b3 + (m0 1) + Bee.b1
    in
    y10 + x9
