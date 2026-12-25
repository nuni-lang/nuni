module Main exposing (main)


swap : ( a, b ) -> ( b, a )
swap ( p, q ) =
    ( q, p )


norm : ( Int, Int ) -> ( Int, ( Int, Int ) )
norm (( x, y ) as point) =
    ( x * x + y * y, point )


main : String
main =
    let
        ( a, b ) =
            ( 3, 4 )

        ( c, d ) =
            swap ( a * 2, b * 2 )

        ( n, ( e, _ ) ) =
            norm ( a, b )
    in
    String.fromInt (a + b)
        ++ " "
        ++ String.fromInt (c - d)
        ++ " "
        ++ String.fromInt n
        ++ " "
        ++ String.fromInt e
