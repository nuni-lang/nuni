-- expect: reject names
-- expect-region: 39:9-39:11
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3 + A.a2 + Bee.b3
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
            Bee.b5 + (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m0 1) + Bee.b3
    in
    y6 + x5


m3 x7 =
    let
        x7 =
            A.a1 + Bee.b5
    in
    x7 + x7
