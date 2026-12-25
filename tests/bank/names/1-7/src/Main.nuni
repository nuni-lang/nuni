-- expect: reject names
-- expect-region: 51:32-51:38
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            b2 + B.b3
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1) + (m0 1)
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
            (m0 1) + B.common + B.b4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0 1) + b2 + A.a2) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m3 1) + b1 + a1 + common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
