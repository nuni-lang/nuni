-- expect: reject syntax
module Main exposing -- c
(..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b1 + B.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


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


m2 x5 =
    let
        y6 =
            B.common + (m0 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            B.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            A.a2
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
            B.common + B.b1 + (m0 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
