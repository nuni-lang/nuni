-- expect: reject syntax
module Main exposing (..

import A exposing (..)
import B exposing (b2)


m0 x1 =
    let
        y2 =
            b2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a4 + a3 + b2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a4
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            A.a4 + A.a3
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
            a4 + a1
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
