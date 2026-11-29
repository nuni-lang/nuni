-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B exposing (b3)
import Missing


m0 x1 =
    let
        y2 =
            A.common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            B.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            B.b3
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
            A.a2 + a3 + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
