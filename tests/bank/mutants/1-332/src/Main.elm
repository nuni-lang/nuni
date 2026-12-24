-- expect: reject patterns
-- expect-region: 47:9-47:11
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    (\y2 -> y2 + A.a4 + a2 + B.common) x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b1 + A.a3 + a4) x5


m3 x7 =
    let
        y8 =
            (m0 1) + (m2 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + a4
    in
    case T1 of
        T1 ->
            y10

        T1 ->
            x9

        T2 ->
            x9
