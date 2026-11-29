-- expect: reject names
-- expect-region: 10:24-10:30
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            B.common + common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b2 + A.a2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            b1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a4 + (m1 1) + (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + b3 + A.a5) x9
