-- expect: reject names
-- expect-region: 10:9-10:11
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        x1 =
            A.a1 + A.a1
    in
    case T1 of
        T1 ->
            x1

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + B.b2) x3


m2 x5 =
    let
        y6 =
            A.a4 + (m0 1)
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
            a4 + A.a3 + A.a3
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m2 1) + A.a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
