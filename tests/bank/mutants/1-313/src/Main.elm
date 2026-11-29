-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a2 + B.b2 + A.a1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a5 + (m0 1) + A.a2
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
            (m0 1) + (m1 1) + a1
    - in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.common
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a5
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            A.a2 + B.common
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
