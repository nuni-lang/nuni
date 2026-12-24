-- expect: reject names
-- expect-region: 20:6-20:10
module Main exposing (..)

import A exposing (..)
import B exposing (b4)


m0 x1 =
    let
        y2 =
            B.b2 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Nope -> Int
m1 x3 =
    let
        y4 =
            A.a4 + A.a4
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a2 + b4
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + a2 + a2) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m2 1) + B.b4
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
            a3 + (m1 1) + (m4 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
