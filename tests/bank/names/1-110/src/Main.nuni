-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b2)
import Missing


m0 x1 =
    let
        y2 =
            A.common + B.common + a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a1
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
            a1 + (m0 1) + (m1 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + a4 + B.b5) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a2 + a2 + B.b4
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
