module Main exposing (main)

import Json


save x =
    Json.encode { value = x, more = [ x ] }


type Rose a = Rose a (List (Rose a)) deriving (Encode, Decode, Ord)


type Big = Big { a : Maybe Int, b : { c : List ( Int, Rose Int ) } } deriving (Encode, Decode)


main : String
main =
    save 1 ++ save "x" ++ save (Just (Rose 1 [ Rose 2 [] ])) ++ Debug.toString (Json.decodeString (Json.encode (Big { a = Nothing, b = { c = [ ( 1, Rose 5 [ Rose 6 [] ] ) ] } })) == Ok (Big { a = Nothing, b = { c = [ ( 1, Rose 5 [ Rose 6 [] ] ) ] } }))
