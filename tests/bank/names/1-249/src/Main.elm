-- expect: reject names
-- expect-region: 40:22-40:28
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.common + A.a1 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a3 + b3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a2 + (m1 1) + A.common
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m2 1) + A.nope
    in
    y8 + x7
