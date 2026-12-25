-- expect: reject names
-- expect-region: 42:6-42:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            Bee.b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            Bee.b1
    in
    y6 + x5


m3 : Nope -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + A.a3
    in
    y8 + x7
