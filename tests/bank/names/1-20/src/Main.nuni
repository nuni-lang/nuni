-- expect: reject names
-- expect-region: 9:9-9:11
module Main exposing (..)

import A exposing (T(..))
import B exposing (b5)


m0 x1 =
    let
        x1 =
            B.b4 + B.b3
    in
    case T1 of
        T1 ->
            x1

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            B.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            A.a1 + A.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5
