-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b5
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
            a1 + (m0 1)
    in
    y4 + x3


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
    let
        y8 =
            (m0 1)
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
            Bee.b1 + (m1 1) + Bee.b2
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            a2 + Bee.b1
    in
    case T1 of
        T1 ->
            y12

        T2 >
            x11
