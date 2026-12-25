-- expect: reject names
-- expect-region: 3:27-3:34
module Main exposing (..)

import A exposing (T(..), nothere)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
