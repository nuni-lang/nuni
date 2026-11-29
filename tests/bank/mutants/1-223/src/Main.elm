-- expect: reject names
module Main exposing (..)


import B exposing (b2)


m0 x1 =
    let
        y2 =
            A.a2 + A.a1 + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + b2) x5
