-- expect: reject names
-- expect-region: 45:38-45:40
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a1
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
            A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common + A.common + (m1 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + A.common + (m1 1) + zz) x7


m4 x9 =
    let
        y10 =
            (m2 1) + b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + A.a1 + B.common + B.b2) x11
