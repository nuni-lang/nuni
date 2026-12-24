-- expect: reject syntax
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            Bee.b2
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
            Bee.b2 + Bee.b2 + A.a2
    in
    case case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            Bee.b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            A.common + (m0 1) + A.a1
    in
    y10 + x9
