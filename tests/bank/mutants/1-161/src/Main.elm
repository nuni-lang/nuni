-- expect: reject types
-- expect-region: 24:17-24:20
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 x1 =
    let
        y2 =
            A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 [1])
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + (m0 1)) x5
