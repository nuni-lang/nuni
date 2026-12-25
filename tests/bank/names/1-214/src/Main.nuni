-- expect: reject names
-- expect-region: 3:31-3:38
module Main exposing (..)

import A exposing (a1, T(..), nothere)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2 + B.b3 + b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1) + A.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + A.common
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m1 1)
    in
    y8 + x7
