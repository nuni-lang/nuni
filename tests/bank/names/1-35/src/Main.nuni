-- expect: reject names
-- expect-region: 17:9-17:11
module Main exposing (..)

import A exposing (a1, a4, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            a5 + A.a1
    in
    y2 + x1


m1 x3 =
    let
        x3 =
            (m0 1)
    in
    case T1 of
        T1 ->
            x3

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.common + (m1 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            A.a4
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
            a5 + (m4 1) + a5
    in
    y12 + x11
