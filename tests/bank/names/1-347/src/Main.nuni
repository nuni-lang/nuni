-- expect: reject names
-- expect-region: 37:22-37:28
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            A.a2 + A.a4 + a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b1 + (m0 1) + B.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
