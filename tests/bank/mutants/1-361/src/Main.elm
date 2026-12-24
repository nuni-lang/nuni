-- expect: reject names
module Main exposing (..)


import B as Bee


m0 x1 =
    let
        y2 =
            A.a4 + Bee.b4
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + Bee.b3) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b3 + (m0 1) + A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + A.a4) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + (m1 1) + Bee.b2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            (m0 1) + Bee.b3
    in
    y12 + x11
