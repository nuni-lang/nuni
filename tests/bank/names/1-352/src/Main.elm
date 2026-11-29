-- expect: reject names
-- expect-region: 49:29-49:35
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + A.a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            B.common
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            (m1 1) + B.b1 + A.nope
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            B.common + A.a3 + (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
