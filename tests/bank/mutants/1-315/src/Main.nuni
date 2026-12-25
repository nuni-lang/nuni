-- expect: reject syntax
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b1 + Bee.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b1 + (m0 1) + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b2 + Bee.common + (m1 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.b4 + Bee.b4 + A.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int m5 x11 =
    let
        y12 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
