-- expect: reject names
-- expect-region: 45:13-45:15
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            B.b1 + A.common + B.common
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
            (m0 1) + A.a2 + B.b3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.a2) x5


m3 : Int -> Int
m3 x7_ =
    let
        y8 =
            B.b4 + B.b3 + B.b4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m0 1)
    in
    y10 + x9
