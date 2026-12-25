module Json.Encode exposing
    ( Value, encode
    , string, int, float, bool, null, maybe
    , list, object, dict
    )

{-| Write JSON.

    link : Link -> Value
    link { url, tags } =
        object
            [ ( "url", string url )
            , ( "tags", list string tags )
            ]

@docs Value, encode, string, int, float, bool, null, maybe, list, object, dict

-}

import Basics exposing (..)
import Char exposing (Char)
import Dict exposing (Dict)
import Elm.Kernel.Host
import Elm.Kernel.String
import Host exposing (Json(..))
import List exposing ((::))
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| A JSON value.
-}
type alias Value =
    Host.Json


{-| -}
string : String -> Value
string =
    JsonString


{-| -}
int : Int -> Value
int =
    JsonInt


{-| JSON has no `NaN` and no infinity: they are written as `null`.
-}
float : Float -> Value
float =
    JsonFloat


{-| -}
bool : Bool -> Value
bool =
    JsonBool


{-| `Nothing` is `null`.

    maybe string link.note

-}
maybe : (a -> Value) -> Maybe a -> Value
maybe encoder a =
    case a of
        Just b ->
            encoder b

        Nothing ->
            JsonNull


{-| -}
null : Value
null =
    JsonNull


{-| An array, given how to write one of its elements.
-}
list : (a -> Value) -> List a -> Value
list element elements =
    JsonList (List.map element elements)


{-| An object of these names and values, in this order. Give each name once: this is not checked, and `decodeString`
refuses an object that has one twice.
-}
object : List ( String, Value ) -> Value
object =
    JsonObject


{-| An object whose names are the keys.
-}
dict : (a -> Value) -> Dict String a -> Value
dict element entries =
    JsonObject (List.map (\( name, value ) -> ( name, element value )) (Dict.toList entries))


{-| The text of a value, each level of it indented by so many spaces; on one line for 0.

    encode 0 (list int [ 1, 2 ]) == "[1,2]"

-}
encode : Int -> Value -> String
encode indent value =
    if indent <= 0 then
        write value (start 0)

    else
        writeIndented (String.repeat indent " ") "\n" value (start 0)


-- Pushing one character keeps the initial reserved buffer, even at length zero.
push : String -> Char -> String
push =
    Elm.Kernel.String.push


write : Value -> String -> String
write value text =
    case value of
        JsonNull ->
            text ++ "null"

        JsonBool True ->
            text ++ "true"

        JsonBool False ->
            text ++ "false"

        JsonInt n ->
            pushInt text n

        JsonFloat x ->
            pushFloat text x

        JsonString s ->
            pushString text s

        JsonList [] ->
            text ++ "[]"

        JsonList (first :: rest) ->
            writeList rest (write first (push text '['))

        JsonObject [] ->
            text ++ "{}"

        JsonObject (( name, first ) :: rest) ->
            writeObject rest (write first (pushName (push text '{') True name))


writeList : List Value -> String -> String
writeList values text =
    case values of
        [] ->
            push text ']'

        value :: rest ->
            writeList rest (write value (push text ','))


writeObject : List ( String, Value ) -> String -> String
writeObject entries text =
    case entries of
        [] ->
            push text '}'

        ( name, value ) :: rest ->
            writeObject rest (write value (pushName text False name))


{-| `line` is a line's end and the spaces before the value's own closing bracket.
-}
writeIndented : String -> String -> Value -> String -> String
writeIndented indent line value text =
    let
        inner =
            line ++ indent

        element one done =
            writeIndented indent inner one (separated done)

        entry ( name, one ) done =
            writeIndented indent inner one (pushString (separated done) name ++ ": ")

        separated done =
            if String.endsWith "[" done || String.endsWith "{" done then
                done ++ inner

            else
                done ++ "," ++ inner
    in
    case value of
        JsonList [] ->
            text ++ "[]"

        JsonList values ->
            List.foldl element (text ++ "[") values ++ line ++ "]"

        JsonObject [] ->
            text ++ "{}"

        JsonObject entries ->
            List.foldl entry (text ++ "{") entries ++ line ++ "}"

        _ ->
            write value text


start : Int -> String
start =
    Elm.Kernel.Host.jsonStart


pushName : String -> Bool -> String -> String
pushName =
    Elm.Kernel.Host.jsonPushName


pushString : String -> String -> String
pushString =
    Elm.Kernel.Host.jsonPushString


pushInt : String -> Int -> String
pushInt =
    Elm.Kernel.Host.jsonPushInt


pushFloat : String -> Float -> String
pushFloat =
    Elm.Kernel.Host.jsonPushFloat
