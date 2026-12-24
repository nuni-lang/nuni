-- expect: reject names
-- expect-region: 25:22-25:24
module Main exposing (..)

import A exposing (a1, a2, a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b3 + A.a4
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
            Bee.b4 + zz
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m0 1) + A.a3 + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1) + Bee.b2
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m3 1) + Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            (m4 1) + Bee.b3 + (m2 1)
    in
    y12 + x11
