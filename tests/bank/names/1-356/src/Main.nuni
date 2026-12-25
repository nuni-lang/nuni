-- expect: reject names
-- expect-region: 18:9-18:11
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            A.a4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        x3 =
            B.b3
    in
    x3 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + (m0 1) + a2
    in
    y6 + x5
