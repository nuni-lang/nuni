-- expect: reject names
-- expect-region: 42:38-42:44
module Main exposing (..)

import A exposing (T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            A.a1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            B.b4 + (m0 1) + (m0 1)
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
            B.common
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b4 + A.a1 + A.common + A.nope
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
