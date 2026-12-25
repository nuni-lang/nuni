-- expect: reject types
-- expect-region: 36:17-36:20
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            B.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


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
    let
        y6 =
            (m0 "0") + b1 + B.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m0 1) + A.a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + B.b2 + (m0 1) + B.b2) x9


m5 x11 =
    (\y12 -> y12 + A.a3 + B.b1) x11
