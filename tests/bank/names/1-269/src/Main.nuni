-- expect: reject names
-- expect-region: 33:20-33:22
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.common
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
            a1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a2 + zz
    in
    y6 + x5
