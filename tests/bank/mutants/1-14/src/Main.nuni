-- expect: reject patterns
-- expect-region: 32:9-32:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            a2 + a2
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            (m0 1) + A.a2 + a5
    in
    case T1 of
        T1 ->
            y6

        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            a2 + a4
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
            (m1 1) + a4 + a5
    in
    y10 + x9
