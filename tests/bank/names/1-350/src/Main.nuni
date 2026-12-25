-- expect: reject names
-- expect-region: 46:6-46:10
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> y2 + A.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a2 + (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            B.common
    in
    y8 + x7


m4 : Nope -> Int
m4 x9 =
    let
        y10 =
            (m1 1) + A.common
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            B.b2 + A.a1
    in
    y12 + x11
