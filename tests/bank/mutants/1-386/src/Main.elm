-- expect: reject names
module Main exposing (..)


import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2 + Bee.b3 + A.a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + Bee.b1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + Bee.b1) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b2 + A.a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
