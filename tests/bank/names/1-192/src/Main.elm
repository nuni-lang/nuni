-- expect: reject names
-- expect-region: 32:33-32:35
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b1 + Bee.common + Bee.b1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1) + Bee.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.common + (m1 1) + zz
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
