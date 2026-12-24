-- expect: reject names
-- expect-region: 23:25-23:31
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            B.common + B.b2 + a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            b3 + B.b2 + common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + B.common + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + (m2 1)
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
            B.b2 + B.b2
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m2 1)
    in
    y12 + x11
