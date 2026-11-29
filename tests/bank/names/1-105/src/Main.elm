-- expect: reject names
-- expect-region: 3:31-3:38
module Main exposing (..)

import A exposing (a2, T(..), nothere)
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + Bee.b3 + A.common) x1


m1 : Int -> Int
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
            A.a2 + (m0 1) + A.a1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            A.a1 + A.a1 + Bee.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m1 1)
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            Bee.b1 + (m0 1) + (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
