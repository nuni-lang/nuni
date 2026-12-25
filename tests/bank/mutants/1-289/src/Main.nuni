-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3 + Bee.b5
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


: m2 Int -> Int
m2 x5 =
    let
        y6 =
            A.a2 + A.a5
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + (m1 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b1 + A.a5
    in
    y10 + x9
