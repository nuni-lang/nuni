-- expect: reject names
-- expect-region: 58:9-58:12
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.common + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a3 + (m2 1)) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a1) x9


m5 x11 =
    let
        x11 =
            B.b1 + A.a2 + B.b4
    in
    case T1 of
        T1 ->
            x11

        T2 ->
            x11
