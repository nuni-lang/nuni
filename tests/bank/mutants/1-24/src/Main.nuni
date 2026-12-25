-- expect: reject syntax
-- expect-region: 29:9-29:10
module Main exposing (..)

import A exposing (a1, a2, a3, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b5 + A.a3 + B.b4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a2 + A.common
    in
    case T1 of
        T1 ->
            y4

        - T2>
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + A.a3 + A.a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            a3 + B.b4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m3 1) + A.a2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    (\y12 -> y12 + (m3 1) + B.b3) x11
