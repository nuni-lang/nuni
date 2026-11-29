-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing b2()


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1 + b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m0 1) + B.b1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            B.b2 + B.b2 + A.a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            B.b2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
