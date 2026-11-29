-- expect: reject syntax
module Main exposing (..)

import A exposing (T(..))
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.common
    in
    y4 + x3


m2 = x5 =
    let
        y6 =
            B.b1 + A.common
    in
    y6 + x5
