-- expect: reject names
-- expect-region: 3:31-3:38
module Main exposing (..)

import A exposing (a5, T(..), nothere)
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.b3 + B.b3 + A.a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            A.common + (m0 1) + A.a5
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            b3 + A.a5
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
            A.common + A.a2
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
