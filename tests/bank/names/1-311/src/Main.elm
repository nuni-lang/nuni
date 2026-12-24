-- expect: reject names
-- expect-region: 11:27-11:33
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b3 + B.b3 + common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + a5
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a1 + (m1 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
