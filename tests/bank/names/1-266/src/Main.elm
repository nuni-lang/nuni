-- expect: reject names
-- expect-region: 11:20-11:26
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3 + A.nope
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b2) x3


m2 x5 =
    let
        y6 =
            B.common + (m0 1)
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
            B.b2 + B.b2 + B.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
