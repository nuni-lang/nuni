-- expect: reject patterns
-- expect-region: 61:9-61:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.common + a1 + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            Bee.b3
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
            Bee.b1 + A.common + A.a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            (m1 1) + Bee.b1
    in
    case T1 of
        T1 ->
            y10

        T1 ->
            x9

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m2 1) + A.common
    in
    y12 + x11
