-- expect: reject types
-- expect-region: 61:17-61:20
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a3 + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a3 + a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.common + Bee.common + A.a1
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
            A.a1 + A.a1
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.b1 + (m3 1) + A.a2
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            (m3 "0")
    in
    y12 + x11
