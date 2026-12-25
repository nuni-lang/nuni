-- expect: reject names
-- expect-region: 30:9-30:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b4 + a2 + A.a5
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            Bee.b4 + a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        x5 =
            a3
    in
    case T1 of
        T1 ->
            x5

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b4 + (m1 1) + (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + a3 + a2) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a3 + A.a2 + a3
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
