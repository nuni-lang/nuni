-- expect: reject names
-- expect-region: 20:6-20:10
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + a2 + a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Nope -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + a1 + A.common
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b2 + (m1 1) + Bee.common
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            Bee.b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            Bee.b1 + A.a2 + (m4 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
