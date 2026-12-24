-- expect: reject names
-- expect-region: 43:1-43:3
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b4 + (m0 1) + B.common
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + (m1 1) + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m2 x5 =
    let
        y6 =
            (m1 1) + (m1 1) + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + b2 + (m1 1)) x7
