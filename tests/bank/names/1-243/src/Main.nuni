-- expect: reject names
-- expect-region: 15:6-15:10
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b3 + a3
    in
    y2 + x1


m1 : Nope -> Int
m1 x3 =
    let
        y4 =
            b2 + B.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.common + a2) x5


m3 x7 =
    let
        y8 =
            A.common + A.a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
