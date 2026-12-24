-- expect: reject names
-- expect-region: 19:38-19:46
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a4 + A.common + a4
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.common + (m0 1) + b2 + A.hidden
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + (m0 1) + a5
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
