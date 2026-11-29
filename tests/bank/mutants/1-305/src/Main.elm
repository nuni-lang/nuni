-- expect: reject syntax
-- expect-region: 39:16-39:18
module Main exposing (..)

import A exposing (a2, a3, a4, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            a4 + B.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a5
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
            (m0 1) + b2
    in
    case T1 of of
        T1 ->
            y6

        T2 ->
            x5
