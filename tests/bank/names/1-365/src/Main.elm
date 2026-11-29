-- expect: reject names
-- expect-region: 56:6-56:10
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b2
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
            A.a3 + A.common + b4
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + B.b1 + B.b4 + B.b1) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + (m1 1) + A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m2 1) + B.b4
    in
    y10 + x9


m5 : Nope -> Int
m5 x11 =
    let
        y12 =
            (m3 1)
    in
    y12 + x11
