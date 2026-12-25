-- expect: reject names
-- expect-region: 8:7-8:9
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B exposing (b2)


m0 x1 =
    (\x1 -> x1 + B.b4 + B.b1 + A.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + A.a2 + a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
