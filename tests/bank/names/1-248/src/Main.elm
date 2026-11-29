-- expect: reject names
-- expect-region: 3:35-3:42
module Main exposing (..)

import A exposing (a1, a2, T(..), nothere)
import B exposing (b5)


m0 x1 =
    let
        y2 =
            B.b3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.a2 + B.b1
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            A.a2 + (m0 1) + B.b4
    in
    y6 + x5
