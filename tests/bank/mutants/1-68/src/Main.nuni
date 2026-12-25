-- expect: reject names
-- expect-region: 28:1-28:3
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 x1 =
    let
        y2 =
            A.a4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b3 + a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m1 x3 =
    let
        y4 =
            B.b3 + a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            a3
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b3 + (m1 1) + (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + a3 + a2) x9
