-- expect: reject names
-- expect-region: 17:30-17:36
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            A.a4 + A.a4 + A.a4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a5 + A.a1 + common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a2 + a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a3 + b2 + A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m1 1)) x9
