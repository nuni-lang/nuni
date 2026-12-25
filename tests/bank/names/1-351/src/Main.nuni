-- expect: reject names
-- expect-region: 11:40-11:46
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2 + B.common + B.common + common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a1 + a3
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a3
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
            a1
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
            a3 + B.b1
    in
    y10 + x9
