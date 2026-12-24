-- expect: reject names
-- expect-region: 34:1-34:3
module Main exposing (..)

import A exposing (..)
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b1 + a2 + A.a1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            a3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a3 + A.common + (m1 1)
    in
    y6 + x5


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a3 + A.common + (m1 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
