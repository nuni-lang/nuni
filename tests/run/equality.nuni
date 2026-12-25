module Main exposing (main)


type Color
    = Red
    | Green
    | Custom Int


check : Bool -> String
check b =
    if b then
        "T"

    else
        "F"


main : String
main =
    check (1 == 1)
        ++ check ("ab" == "ab")
        ++ check ([ 1, 2 ] == [ 1, 2 ])
        ++ check ([ 1, 2 ] == [ 1, 3 ])
        ++ check (( 1, "a" ) == ( 1, "a" ))
        ++ check (Custom 3 == Custom 3)
        ++ check (Red == Green)
        ++ check (Just [ Red ] /= Just [ Red ])
        ++ " "
        ++ check ("apple" < "banana")
        ++ check ([ 1, 2, 3 ] < [ 1, 2 ])
        ++ check (( 2, "a" ) > ( 1, "z" ))
        ++ check (compare 3 3 == EQ)
        ++ check (max "b" "a" == "b")
