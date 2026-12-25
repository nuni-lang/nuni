-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (a1, a3, a4, T(..))
import B exposing (b3)
import Missing


m0 x1 =
    let
        y2 =
            a4 + a3 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            B.b4 + (m0 1) + (m0 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            a1 + B.b4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            a3 + B.b1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
