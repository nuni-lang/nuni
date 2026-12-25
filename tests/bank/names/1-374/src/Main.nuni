-- expect: reject names
-- expect-region: 7:6-7:10
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Nope -> Int
m0 x1 =
    let
        y2 =
            a3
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
            (m0 1) + A.a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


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


m3 x7 =
    let
        y8 =
            a2 + (m2 1)
    in
    y8 + x7
