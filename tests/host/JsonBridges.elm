module Main exposing (main)

import Json
import Json.Decode as D
import Json.Encode as E


type S = A | B Int deriving (Encode, Decode)


main : String
main =
    E.encode 2 (E.object [ ( "s", Json.value [ A, B 2 ] ), ( "r", Json.value { x = ( 1, "a" ), y = {} } ), ( "f", E.float (0 / 0) ), ( "g", Json.value (0 / 0) ) ])
        ++ Debug.toString (D.decodeString (D.map2 Tuple.pair (D.field "s" Json.decoder) (D.field "n" D.int)) "{\"s\":[\"A\",{\"B\":2}],\"n\":3}" == Ok ( [ A, B 2 ], 3 ))
        ++ Json.encode "\u{0001}\"\\é"
        ++ Debug.toString (Json.decodeString "[1,1e400]" == Ok [ 1.0 ])
        ++ Debug.toString (Json.decodeString "{\"a\":1,\"a\":2}" == Ok { a = 1 })
        ++ Debug.toString (Json.decodeString "9223372036854775808" == Ok 1)
