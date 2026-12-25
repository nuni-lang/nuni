-- expect: reject names
-- expect-region: 9:35-9:41
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + b2 + a2 + A.a2 + common) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
