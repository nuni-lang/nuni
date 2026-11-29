-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b4 + Bee.b1 + a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.common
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
            in
    Bee.b1
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            Bee.b2 + Bee.b2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            A.a2
    in
    y12 + x11
