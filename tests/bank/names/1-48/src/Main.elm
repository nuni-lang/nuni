-- expect: reject names
-- expect-region: 29:33-29:39
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + b1 + B.b1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + B.common + common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
