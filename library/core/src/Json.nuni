module Json exposing
    ( encode, decode, decodeString, Error, errorToString
    , decoder, value
    )

{-| Write values as JSON and read them.

    type alias Link =
        { url : String, tags : List String, note : Maybe String }

    Json.encode { url = "https://elm-lang.org", tags = [], note = Nothing }
        == """{"note":null,"tags":[],"url":"https://elm-lang.org"}"""

    link : Result Json.Error Link
    link =
        Json.decodeString """{ "url": "https://elm-lang.org", "tags": [] }"""

This works for numbers, strings, lists, dictionaries, records and so on, and for the types of your own that say so with
`deriving (Encode, Decode)`; `Codec` tells what they look like. For JSON of another shape there are `Json.Decode` and
`Json.Encode`, and both ways can be used together.

@docs encode, decode, decodeString, Error, errorToString


# With decoders and encoders

@docs decoder, value

-}

import Basics exposing (..)
import Codec exposing (Decode, Encode, Reader(..), Writer(..))
import Elm.Kernel.Host
import Host exposing (Json(..), JsonDecoder(..), Problem(..), boolAt, expected, floatAt, intAt, stringAt)
import Json.Decode as Decode
import Json.Encode as Encode
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)


{-| The text of a value, on one line. The fields of a record are in the order of their names. JSON has no `NaN` and no
infinity: they are written as `null`.
-}
encode : Encode a => a -> String
encode a =
    let
        (Text text) =
            Codec.encode a (Text (Elm.Kernel.Host.jsonStart 0))
    in
    text


{-| Read bytes, such as the body of a request, which have to be UTF-8.
-}
decode : Decode a => Host.Bytes -> Result Error a
decode bytes =
    Decode.decodeBytes decoder bytes


{-| Read a text.
-}
decodeString : Decode a => String -> Result Error a
decodeString text =
    Decode.decodeString decoder text


{-| What is wrong, and where.
-}
type alias Error =
    Decode.Error


{-| An error in words: `links[2].url: expected a string, but this is a number`.
-}
errorToString : Error -> String
errorToString =
    Decode.errorToString


{-| Reads a value as `decode` does, in a decoder of your own.

    Decode.field "links" Json.decoder

-}
decoder : Decode a => Decode.Decoder a
decoder =
    JsonDecoder (\text nodes node -> Codec.decode (Node text nodes node))


{-| Writes a value as `encode` does, in an encoder of your own.
-}
value : Encode a => a -> Encode.Value
value a =
    case Codec.encode a (Tree []) of
        Tree (One done :: _) ->
            done

        _ ->
            JsonNull



-- WRITING TEXT


type Text
    = Text String


instance Writer Text where
    writeNull (Text text) =
        Text (text ++ "null")

    writeBool b (Text text) =
        if b then
            Text (text ++ "true")

        else
            Text (text ++ "false")

    writeInt n (Text text) =
        Text (Elm.Kernel.Host.jsonPushInt text n)

    writeFloat x (Text text) =
        Text (Elm.Kernel.Host.jsonPushFloat text x)

    writeString s (Text text) =
        Text (Elm.Kernel.Host.jsonPushString text s)

    startList _ (Text text) =
        Text (text ++ "[")

    nextItem first (Text text) =
        if first then
            Text text

        else
            Text (text ++ ",")

    endList (Text text) =
        Text (text ++ "]")

    startObject _ (Text text) =
        Text (text ++ "{")

    nextField first name (Text text) =
        Text (Elm.Kernel.Host.jsonPushName text first name)

    endObject (Text text) =
        Text (text ++ "}")



-- WRITING A VALUE


{-| What is not finished, the innermost first.
-}
type Tree
    = Tree (List Part)


type Part
    = One Json
    | Items (List Json)
    | Fields (List ( String, Json ))
    | Name String


put : Json -> Tree -> Tree
put json (Tree parts) =
    case parts of
        (Items items) :: rest ->
            Tree (Items (List.push json items) :: rest)

        (Name name) :: (Fields fields) :: rest ->
            Tree (Fields (List.push ( name, json ) fields) :: rest)

        _ ->
            Tree (One json :: parts)


start : Part -> Tree -> Tree
start part (Tree parts) =
    Tree (part :: parts)


end : Tree -> Tree
end (Tree parts) =
    case parts of
        (Items items) :: rest ->
            put (JsonList items) (Tree rest)

        (Fields fields) :: rest ->
            put (JsonObject fields) (Tree rest)

        _ ->
            Tree parts


instance Writer Tree where
    writeNull =
        put JsonNull

    writeBool b =
        put (JsonBool b)

    writeInt n =
        put (JsonInt n)

    writeFloat x =
        put (JsonFloat x)

    writeString s =
        put (JsonString s)

    startList _ =
        start (Items [])

    nextItem _ tree =
        tree

    endList =
        end

    startObject _ =
        start (Fields [])

    nextField _ name =
        start (Name name)

    endObject =
        end



-- READING


{-| A text, its index and the node of a value there: see runtime/src/json.c.
-}
type Node
    = Node String String Int


instance Reader Node where
    readNull (Node _ nodes node) =
        kindOf nodes node == 0

    readBool (Node text nodes node) =
        boolAt text nodes node

    readInt (Node text nodes node) =
        intAt text nodes node

    readFloat (Node text nodes node) =
        floatAt text nodes node

    readString (Node text nodes node) =
        stringAt text nodes node

    foldItems f done (Node text nodes node) =
        if kindOf nodes node == 6 then
            itemsFrom f text nodes (node + 1) (after nodes node) 0 done

        else
            expected "an array" nodes node

    foldFields f done (Node text nodes node) =
        if kindOf nodes node == 7 then
            fieldsFrom f text nodes (node + 1) (after nodes node) done

        else
            expected "an object" nodes node

    findField name (Node text nodes node) =
        if kindOf nodes node == 7 then
            let
                found =
                    find text nodes node name
            in
            if found < 0 then
                Nothing

            else
                Just (Node text nodes found)

        else
            Nothing

    readObject (Node _ nodes node) =
        if kindOf nodes node == 7 then
            Ok ()

        else
            expected "an object" nodes node

    onlyField (Node text nodes node) =
        let
            next =
                after nodes node
        in
        if kindOf nodes node == 7 && next > node + 1 && after nodes (node + 2) == next then
            Just ( textOf text nodes (node + 1), Node text nodes (node + 2) )

        else
            Nothing

    itemOf i count (Node text nodes node) =
        if kindOf nodes node == 6 then
            let
                end_ =
                    after nodes node
            in
            if itemCount nodes (node + 1) end_ 0 == count then
                Ok (Node text nodes (itemAt nodes i (node + 1)))

            else
                Err (Problem "" ("expected " ++ String.fromInt count ++ " elements"))

        else
            expected "an array" nodes node


itemCount : String -> Int -> Int -> Int -> Int
itemCount nodes node end_ count =
    if node == end_ then
        count

    else
        itemCount nodes (after nodes node) end_ (count + 1)


itemAt : String -> Int -> Int -> Int
itemAt nodes i node =
    if i <= 0 then
        node

    else
        itemAt nodes (i - 1) (after nodes node)


itemsFrom : (Int -> Node -> b -> Result Problem b) -> String -> String -> Int -> Int -> Int -> b -> Result Problem b
itemsFrom f text nodes node end_ i done =
    if node == end_ then
        Ok done

    else
        case f i (Node text nodes node) done of
            Ok next ->
                itemsFrom f text nodes (after nodes node) end_ (i + 1) next

            Err why ->
                Err why


fieldsFrom : (String -> Node -> b -> Result Problem b) -> String -> String -> Int -> Int -> b -> Result Problem b
fieldsFrom f text nodes node end_ done =
    if node == end_ then
        Ok done

    else
        case f (textOf text nodes node) (Node text nodes (node + 1)) done of
            Ok next ->
                fieldsFrom f text nodes (after nodes (node + 1)) end_ next

            Err why ->
                Err why


{-| 0 null, 1 a Bool, 2 a whole number, 3 another, 4 a string, 5 one with escapes, 6 an array, 7 an object.
-}
kindOf : String -> Int -> Int
kindOf =
    Elm.Kernel.Host.jsonKind


after : String -> Int -> Int
after =
    Elm.Kernel.Host.jsonNext


find : String -> String -> Int -> String -> Int
find =
    Elm.Kernel.Host.jsonFind


textOf : String -> String -> Int -> String
textOf =
    Elm.Kernel.Host.jsonText
