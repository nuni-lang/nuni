-- expect: reject names
-- expect-region: 19:22-19:24
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b5)


m0 x1 =
    let
        y2 =
            A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + zz
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a1 + B.common + B.b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1) + A.a2 + B.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
