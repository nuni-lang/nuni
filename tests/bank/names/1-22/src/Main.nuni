-- expect: reject names
-- expect-region: 33:6-33:10
module Main exposing (..)

import A exposing (a2, a3, a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a5 + A.a1 + a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a5 + Bee.b3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Nope -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + a3 + Bee.common
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b1 + (m2 1) + A.a4
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            A.a3
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
