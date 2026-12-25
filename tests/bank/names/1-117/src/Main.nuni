-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a2, a4, T(..), nothere)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + A.common + a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + Bee.b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            Bee.b2 + A.a2
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + (m1 1) + a2
    in
    y10 + x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m2 1) + (m4 1) + A.a2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
