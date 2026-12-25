-- expect: reject names
-- expect-region: 22:10-22:13
module Main exposing (..)

import A exposing (a2, a3, a5, T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a5
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + B.b1 + B.b1
    in
    y4 + x3_


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    y6 + x5
