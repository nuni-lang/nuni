-- expect: reject names
-- expect-region: 32:44-32:46
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a2 + Bee.common + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.common + (m0 1) + (m1 1) + zz
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
