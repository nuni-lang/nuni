module Main exposing (main)

-- differential-only: Elm takes past 120 s on x_30, writing its type as a tree into .elmi


x0 : Int
x0 =
    1


x1 =
    ( x0, x0 )


x2 =
    ( x1, x1 )


x3 =
    ( x2, x2 )


x4 =
    ( x3, x3 )


x5 =
    ( x4, x4 )


x6 =
    ( x5, x5 )


x7 =
    ( x6, x6 )


x8 =
    ( x7, x7 )


x9 =
    ( x8, x8 )


x10 =
    ( x9, x9 )


x11 =
    ( x10, x10 )


x12 =
    ( x11, x11 )


x13 =
    ( x12, x12 )


x14 =
    ( x13, x13 )


x15 =
    ( x14, x14 )


x16 =
    ( x15, x15 )


x17 =
    ( x16, x16 )


x18 =
    ( x17, x17 )


x19 =
    ( x18, x18 )


x20 =
    ( x19, x19 )


x21 =
    ( x20, x20 )


x22 =
    ( x21, x21 )


x23 =
    ( x22, x22 )


x24 =
    ( x23, x23 )


x25 =
    ( x24, x24 )


x26 =
    ( x25, x25 )


x27 =
    ( x26, x26 )


x28 =
    ( x27, x27 )


x29 =
    ( x28, x28 )


x30 =
    ( x29, x29 )


y0 : Int
y0 =
    2


y1 =
    ( y0, x0 )


y2 =
    ( y1, x1 )


y3 =
    ( y2, x2 )


y4 =
    ( y3, x3 )


y5 =
    ( y4, x4 )


y6 =
    ( y5, x5 )


y7 =
    ( y6, x6 )


y8 =
    ( y7, x7 )


y9 =
    ( y8, x8 )


y10 =
    ( y9, x9 )


y11 =
    ( y10, x10 )


y12 =
    ( y11, x11 )


y13 =
    ( y12, x12 )


y14 =
    ( y13, x13 )


y15 =
    ( y14, x14 )


y16 =
    ( y15, x15 )


y17 =
    ( y16, x16 )


y18 =
    ( y17, x17 )


y19 =
    ( y18, x18 )


y20 =
    ( y19, x19 )


y21 =
    ( y20, x20 )


y22 =
    ( y21, x21 )


y23 =
    ( y22, x22 )


y24 =
    ( y23, x23 )


y25 =
    ( y24, x24 )


y26 =
    ( y25, x25 )


y27 =
    ( y26, x26 )


y28 =
    ( y27, x27 )


y29 =
    ( y28, x28 )


y30 =
    ( y29, x29 )


main : String
main =
    if Tuple.first x30 == Tuple.first y30 then
        "equal"

    else
        "differ"
