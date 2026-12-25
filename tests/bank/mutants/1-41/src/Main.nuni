-- expect: reject syntax
-- expect-region: 3:20-3:21
module Main exposing (..)

import A exposing (. ..)
import B as Bee


m0 x1 =
    let
        y2 =
            a4 + a1
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1)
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
            A.a4 + (m1 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.b1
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


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a1 + (m4 1) + A.a3
    in
    y12 + x11
