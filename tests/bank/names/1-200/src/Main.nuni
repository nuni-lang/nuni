-- expect: reject names
-- expect-region: 20:6-20:10
module Main exposing (..)

import A exposing (a3, T(..))
import B exposing (b4)


m0 x1 =
    let
        y2 =
            b4 + A.a3
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Nope -> Int
m1 x3 =
    let
        y4 =
            A.common + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            b4 + A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1)
    in
    y8 + x7
