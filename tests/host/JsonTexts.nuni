module Main exposing (main)

{-| Each line of the input is `valid` or `invalid` and a text in hexadecimal: what `Json.Decode` says of it is
compared with that, and one that is valid has to be the same after it is written and read again. The texts are
those of JSONTestSuite (JsonTexts.txt says whose) and others, with the rules of `decodeString`.
-}

import Bytes exposing (Bytes)
import Console
import Json.Decode as Decode
import Json.Encode as Encode
import Task exposing (Task)


digit : Int -> Int
digit code =
    if code < 58 then
        code - 48

    else
        code - 87


unhex : List Int -> List Int -> Bytes
unhex digits done =
    case digits of
        a :: b :: rest ->
            unhex rest (List.push (digit a * 16 + digit b) done)

        _ ->
            Bytes.fromList done


wrong : ( String, String ) -> Maybe String
wrong ( expected, hex ) =
    case ( expected, Decode.decodeBytes Decode.value (unhex (Bytes.toList (Bytes.fromString hex)) []) ) of
        ( "valid", Ok value ) ->
            let
                again indent =
                    Decode.decodeString Decode.value (Encode.encode indent value) |> Result.map (Encode.encode 0)
            in
            if again 0 == Ok (Encode.encode 0 value) && again 3 == again 0 then
                Nothing

            else
                Just ("not the same when written: " ++ hex)

        ( "invalid", Err (Decode.Malformed _) ) ->
            Nothing

        ( _, Ok _ ) ->
            Just ("accepted: " ++ hex)

        ( _, Err error ) ->
            Just (Decode.errorToString error ++ ": " ++ hex)


main : Task String ()
main =
    Console.readAll
        |> Task.map
            (\all ->
                let
                    texts =
                        List.filterMap
                            (\line ->
                                case String.words line of
                                    [ "|", _ ] ->
                                        Nothing

                                    [ expected, hex ] ->
                                        Just ( expected, hex )

                                    _ ->
                                        Nothing
                            )
                            (String.lines all)
                in
                String.join "\n" ((String.fromInt (List.length texts) ++ " texts") :: List.filterMap wrong texts)
            )
        |> Task.andThen Console.print
