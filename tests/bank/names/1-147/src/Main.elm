-- expect: reject names
-- expect-region: 38:22-38:28
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3 + b2 + A.a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + b2 + A.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + A.nope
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
            (m0 1) + B.b1 + B.common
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
            (m1 1) + B.common
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
