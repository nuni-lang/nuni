-- expect: reject names
-- expect-region: 25:22-25:28
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.common + Bee.b2 + Bee.b4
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
            (m0 1) + A.nope
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + Bee.b3
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m0 1) + (m1 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
