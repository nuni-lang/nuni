-- expect: reject patterns
-- expect-region: 35:5-37:15
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2 + B.b2 + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a1 + A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common + A.a2 + B.b3
    in
    case T1 of
        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b1 + (m1 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a2 + (m1 1)) x9
