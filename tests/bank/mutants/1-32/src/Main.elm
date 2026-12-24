-- expect: reject types
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> U -> Maybe String
v3 p1 p2 =
    Nothing


v5 : String -> List Int
v5 p4 =
    List.map( (\e6 -> 68) [])


v8 : String -> List Int
v8 p7 =
    case (v3 (Just p7) C) of
        Just x9 ->
            let
                l10 =
                    { a = ({ a = 5, b = p7 }).a, b = (String.fromInt 73) }
            in
            []

        Nothing ->
            case C of
                A n11 ->
                    (List.map (\e13 -> (n11 + n11)) [])

                B s12 ->
                    ((List.length []) :: (v5 "s26"))

                C ->
                    (v5 p7)
