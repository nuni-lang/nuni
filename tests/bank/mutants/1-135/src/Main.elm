-- expect: reject syntax
module Main  (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            A.a2 + a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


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


m3 x7 =
    let
        y8 =
            (m2 1)
    in
    y8 + x7
