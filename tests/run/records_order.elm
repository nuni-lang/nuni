module Main exposing (main)

-- A record alias's constructor evaluates its arguments in the order written, whatever order
-- the record holds its fields in.


type alias Point =
    { zeta : Int, alpha : Int }


main : String
main =
    String.fromInt (Point (Debug.todo "first") (Debug.todo "second")).alpha
