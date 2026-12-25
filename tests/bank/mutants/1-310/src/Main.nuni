-- expect: reject names
-- expect-region: 21:5-21:7
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b4 + Bee.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4_ =
            A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
