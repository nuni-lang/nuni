-- elmx-test: eval.float.arith
module Main exposing (main)

-- Floats where values are uniform: in records, tuples and constructors, captured by closures,
-- passed to unknown functions and held by partial applications. Each is the same value back.


type Shape
    = Circle Float
    | Rect Float Float String


area : Shape -> Float
area shape =
    case shape of
        Circle r ->
            3 * r * r

        Rect w h _ ->
            w * h


scale : Float -> Float -> Float
scale k x =
    k * x


twice : (a -> a) -> a -> a
twice f x =
    f (f x)


weigh : Float -> Int -> String -> Float -> Float
weigh a n s b =
    a + toFloat n + b


show : List Float -> String
show xs =
    String.join " " (List.map String.fromFloat xs)


main : String
main =
    let
        point =
            { x = 0.1, y = -0.0, name = "p", z = 1.0e300 }

        moved =
            { point | y = point.y * 2, z = point.z * 1.0e10 }

        pair =
            ( 2.5, ( "q", 0.30000000000000004 ) )

        k =
            1.5

        by =
            scale 1.0e-310

        partial =
            weigh 0.25 2

        shapes =
            [ Circle 0.5, Rect 1.5 2 "r" ]
    in
    String.join "\n"
        [ show [ point.x, point.y, point.z, moved.y, moved.z ]
        , show [ Tuple.first pair, Tuple.second (Tuple.second pair) ]
        , show (List.map (\x -> x * k) [ 1, 2.5, -0.0 ])
        , show [ by 1, twice by 1.0e300, twice (scale 0.1) 3, partial "s" 0.125 ]
        , show (List.map area shapes)
        , show (List.map2 (\a b -> a - b) [ 1, 0.5 ] [ 0.25, 0.125 ])
        , show [ List.sum [], List.sum [ 0.5, 0.25 ], List.product [ 1.5, 2 ], List.product [] ]
        ]
