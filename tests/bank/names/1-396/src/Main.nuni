-- expect: reject names
-- expect-region: 49:34-49:40
module Main exposing (..)

import A exposing (a1, a2, a3, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a3 + A.a2 + a3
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
            a5 + Bee.common + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            Bee.b4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a3 + (m1 1) + A.nope) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
