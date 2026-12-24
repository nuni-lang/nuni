-- expect: reject names
-- expect-region: 29:13-29:20
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.b1 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int Int
m2 x5 =
    let
        y6 =
            (m1 1) + B.b2 + A.a4
    in
    y6 + x5
