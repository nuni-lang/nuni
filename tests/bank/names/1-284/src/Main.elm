-- expect: reject names
-- expect-region: 10:24-10:30
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            A.common + common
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
            B.b2 + b2 + A.a4
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m0 1) + A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
