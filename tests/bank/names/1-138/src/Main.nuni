-- expect: reject names
-- expect-region: 58:51-58:59
module Main exposing (..)

import A exposing (a2, a5, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.a3 + A.a1 + A.a5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1)) x3


m2 x5 =
    let
        y6 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + Bee.b4) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b5
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    (\y12 -> y12 + Bee.common + (m2 1) + (m2 1) + A.hidden) x11
