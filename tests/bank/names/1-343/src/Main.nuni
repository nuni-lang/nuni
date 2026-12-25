-- expect: reject names
-- expect-region: 24:34-24:40
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 x1 =
    let
        y2 =
            B.b2 + b2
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
            a3 + a2 + B.common + common
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1 + a3
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            A.a3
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
            a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
