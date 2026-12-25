-- expect: reject types
-- expect-region: 56:23-56:25
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a2 + A.common + Bee.b3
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


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + (m0 1) + A.a2
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m3 1) + (m0 ) + Bee.b3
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
            (m1 1) + Bee.common
    in
    y12 + x11
