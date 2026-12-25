-- expect: reject names
-- expect-region: 28:1-28:3
module Main exposing (..)

import A exposing (a3, a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b3
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a5 + A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m1 x3 =
    let
        y4 =
            A.a5 + A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2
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
            Bee.b1 + (m1 1) + (m0 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a4 + A.a1) x9
