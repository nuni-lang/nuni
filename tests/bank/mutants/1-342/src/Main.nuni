-- expect: reject names
-- expect-region: 31:13-31:16
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b2 + A.a2 + B.common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b5 + B.b4 + A.common
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m1 1) + B.b4 + (m0 1)
    in
    case T1 of
        T1 ->
            y6_

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            B.b3
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            (m1 1) + B.b1
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            a1 + B.b4 + (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
