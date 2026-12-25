-- expect: reject names
-- expect-region: 52:6-52:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3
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
            Bee.b4 + a1 + a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + (m1 1) + Bee.b4
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Nope -> Int
m4 x9 =
    (\y10 -> y10 + A.a2 + a2 + (m2 1)) x9


m5 x11 =
    let
        y12 =
            (m0 1) + Bee.b4 + (m2 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
