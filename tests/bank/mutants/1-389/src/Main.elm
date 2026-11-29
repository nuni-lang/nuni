-- expect: reject names
module Main exposing (..)


import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a1 + B.common + B.b2) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + (m0 1) + A.a3) x5


m3 x7 =
    let
        y8 =
            (m1 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + a4 + b2) x9


m5 x11 =
    let
        y12 =
            B.b2 + B.b4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
