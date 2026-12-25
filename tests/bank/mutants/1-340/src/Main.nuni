-- expect: reject syntax
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a4
    in
    case T1 of
        T1 -y2
            >

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b5 + Bee.common + Bee.b5) x3


m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1)
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + Bee.common
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            Bee.b5 + (m0 1) + (m1 1)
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
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
