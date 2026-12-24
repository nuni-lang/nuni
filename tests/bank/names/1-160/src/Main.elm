-- expect: reject names
-- expect-region: 3:27-3:34
module Main exposing (..)

import A exposing (T(..), nothere)
import B as Bee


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


m1 x3 =
    let
        y4 =
            A.a2 + A.a4 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.a3 + Bee.b2) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a2 + Bee.b3
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.common + A.a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
