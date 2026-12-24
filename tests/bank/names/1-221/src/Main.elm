-- expect: reject names
-- expect-region: 7:6-7:10
module Main exposing (..)

import A exposing (..)
import B exposing (b2)


m0 : Nope -> Int
m0 x1 =
    let
        y2 =
            A.a2
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            (m0 1) + b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m1 1) + (m1 1) + A.a1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            (m1 1) + a3 + B.common
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            A.common + B.b4 + B.common
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
