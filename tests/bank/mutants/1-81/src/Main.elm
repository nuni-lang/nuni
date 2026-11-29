-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            A.a1 + A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    -- c
let
        y4 =
            A.common + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + A.a1 + A.a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            B.common + (m1 1)
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m4 1) + B.common
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
