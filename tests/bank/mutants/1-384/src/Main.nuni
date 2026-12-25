-- expect: reject names
-- expect-region: 17:13-17:15
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            a1 + a4 + B.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            X1


m1 x3 =
    let
        y4 =
            A.a4 + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
