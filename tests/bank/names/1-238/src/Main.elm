-- expect: reject names
-- expect-region: 41:33-41:35
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b4 + Bee.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a1 + Bee.common + zz
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            Bee.b2 + (m2 1) + A.a2
    in
    y10 + x9
