-- expect: reject names
-- expect-region: 11:32-11:38
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            b1 + A.a2 + A.a2 + A.nope
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            b1 + A.a2 + A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
