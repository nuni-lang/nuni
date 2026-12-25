-- expect: reject names
-- expect-region: 51:36-51:44
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + B.b2 + B.b1 + A.a1) x1


m1 x3 =
    let
        y4 =
            B.common + A.a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + B.b2) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m2 1)) x7


m4 x9 =
    let
        y10 =
            (m0 1) + B.b2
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
            A.a1 + B.b1 + (m4 1) + A.hidden
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
