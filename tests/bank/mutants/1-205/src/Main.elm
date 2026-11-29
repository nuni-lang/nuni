-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a2, m1 T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.common + A.a2 + B.common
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
            A.common + a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1)
    in
    y6 + x5
