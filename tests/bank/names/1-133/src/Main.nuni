-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a1, a2, T(..), nothere)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b1 + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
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
            (m0 1) + (m1 1) + a1
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + (m2 1) + A.a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
