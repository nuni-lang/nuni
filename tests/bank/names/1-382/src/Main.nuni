-- expect: reject names
-- expect-region: 10:20-10:28
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b2)


m0 x1 =
    let
        y2 =
            B.b3 + A.hidden
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            a3 + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
