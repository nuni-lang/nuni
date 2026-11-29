-- expect: reject names
-- expect-region: 19:27-19:33
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            a5 + b4 + B.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a2 + B.b3 + common
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + a5
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
