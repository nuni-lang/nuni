-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a1, a2, T(..), nothere)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.common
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
            b1 + A.a2 + A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            a2 + (m0 1) + B.common
    in
    y10 + x9
