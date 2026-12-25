-- expect: reject names
-- expect-region: 44:25-44:33
module Main exposing (..)

import A exposing (a1, a3, a4, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            b2 + a3 + b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a3 + B.b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.common + (m0 1) + A.a3
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            a3 + A.a3 + A.hidden
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
