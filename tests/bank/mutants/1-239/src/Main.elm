-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a5, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.b2 + b3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1 + A.a5
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b2 + a5) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (
      m2 1) + b3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
