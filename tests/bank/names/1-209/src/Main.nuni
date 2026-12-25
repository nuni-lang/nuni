-- expect: reject names
-- expect-region: 24:32-24:38
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.common + b1 + A.a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a4 + a3 + A.a2 + common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m1 1)) x5
