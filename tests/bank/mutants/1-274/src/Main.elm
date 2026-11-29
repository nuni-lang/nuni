-- expect: reject syntax
-- expect-region: 1:1-1:1
Main module exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + a4 + a4) x5


m3 x7 =
    (\y8 -> y8 + B.b3 + A.a2 + A.a4) x7


m4 x9 =
    let
        y10 =
            B.b1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
