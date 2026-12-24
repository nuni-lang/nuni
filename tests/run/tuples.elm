module Main exposing (main)


swap : ( a, b ) -> ( b, a )
swap ( a, b ) =
    ( b, a )


sum3 : ( Int, Int, Int ) -> Int
sum3 ( a, b, c ) =
    a + b + c


describe : ( Int, String ) -> String
describe pair =
    case pair of
        ( 0, s ) ->
            "zero " ++ s

        ( n, "" ) ->
            "empty " ++ String.fromInt n

        ( n, s ) ->
            s ++ String.fromInt n


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    let
        ( x, y ) =
            swap ( "left", 7 )

        ( ( p, q ), ( r, ( t, u ) ) ) =
            ( ( 1, 2 ), ( "a", ( 3, "b" ) ) )
    in
    String.fromInt x
        ++ y
        ++ " "
        ++ String.fromInt (sum3 ( 1, 2, 3 ))
        ++ " "
        ++ describe ( 0, "a" )
        ++ ","
        ++ describe ( 5, "" )
        ++ ","
        ++ describe ( 2, "b" )
        ++ " "
        ++ String.fromInt (Tuple.first ( 1, "z" ))
        ++ Tuple.second ( 1, "z" )
        ++ " "
        ++ String.fromInt (Tuple.first (Tuple.mapFirst ((+) 1) ( 1, "q" )))
        ++ " "
        ++ String.fromInt (p + q + t)
        ++ r
        ++ u
        ++ " "
        ++ bool (( 1, "a" ) == ( 1, "a" ))
        ++ bool (( 1, "a" ) == ( 1, "b" ))
