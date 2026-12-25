module Codec exposing
    ( Encode(..), Decode(..)
    , via, check
    , Writer(..), Reader(..), Problem, problem, problemToString
    , writeEntries, readEntries
    , startRecord, writeField, endRecord, startTuple, writePart, endTuple, writeUnit
    , writeTag, startTag, writeArgument, endTag
    , field, isRecord, part, readUnit, readTag, bareTag, argument, noTag
    )

{-| Turn values into a format such as JSON and back. A format is a `Writer` and a `Reader`; see `Json` for one.

Records and tuples can be written and read if their parts can. For a type of your own, say so:

    type Status
        = Draft
        | Published { by : String, at : Int }
        deriving (Encode, Decode)

What is written has the names of the fields and constructors:

  - A record is an object: `{ "at": 5, "by": "Ann" }`.
  - A constructor alone is its name, `"Draft"`; with a value it is an object of one field, `{ "Published": … }`; with
    several values they are in an array.
  - Lists, sets and tuples are arrays. `()` and `Nothing` are `null`, and `Just a` is written as `a`.
  - A `Dict` whose keys are strings is an object, and any other an array of pairs.

What is read may have fields that the type does not name. A field that is a `Maybe` may be missing.

@docs Encode, Decode


# Instances of your own

@docs via, check


# Formats

@docs Writer, Reader, Problem, problem, problemToString, writeEntries, readEntries


# What `deriving` is made of

@docs startRecord, writeField, endRecord, startTuple, writePart, endTuple, writeUnit
@docs writeTag, startTag, writeArgument, endTag
@docs field, isRecord, part, readUnit, readTag, bareTag, argument, noTag

-}

import Basics exposing (..)
import Char exposing (Char)
import Dict exposing (Dict)
import Host exposing (Problem(..))
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import Set exposing (Set)
import String exposing (String)



-- CLASSES


{-| The types whose values can be written.
-}
class Encode a where
    encode : Writer w => a -> w -> w

    -- What a `Dict` with such keys is.
    encodeEntries : (Encode v, Writer w) => List ( a, v ) -> w -> w
    encodeEntries entries to =
        writeList entries to


{-| The types whose values can be read.
-}
class Decode a where
    decode : Reader r => r -> Result Problem a

    -- What a field is that is not there, if it may be missing.
    absent : Maybe a
    absent =
        Nothing

    decodeEntries : (Decode v, Reader r) => r -> Result Problem (List ( a, v ))
    decodeEntries from =
        readList from


{-| A format that is being written: each function adds something at the end. Between `startList` and `endList` each
element comes after a `nextItem`, and between `startObject` and `endObject` each value after a `nextField`; both are
told whether it is the first. The numbers are how many will come.
-}
class Writer w where
    writeNull : w -> w

    writeBool : Bool -> w -> w

    writeInt : Int -> w -> w

    writeFloat : Float -> w -> w

    writeString : String -> w -> w

    startList : Int -> w -> w

    nextItem : Bool -> w -> w

    endList : w -> w

    startObject : Int -> w -> w

    nextField : Bool -> String -> w -> w

    endObject : w -> w


{-| A value in a format that is being read. `foldItems` and `foldFields` go through an array, with the position of each
element, and through an object, with the names.
-}
class Reader r where
    readNull : r -> Bool

    readBool : r -> Result Problem Bool

    readInt : r -> Result Problem Int

    readFloat : r -> Result Problem Float

    readString : r -> Result Problem String

    foldItems : (Int -> r -> b -> Result Problem b) -> b -> r -> Result Problem b

    foldFields : (String -> r -> b -> Result Problem b) -> b -> r -> Result Problem b

    -- The value of a field, if this is an object that has it.
    findField : String -> r -> Maybe r

    readObject : r -> Result Problem ()

    -- The only field of an object that has one.
    onlyField : r -> Maybe ( String, r )

    -- The element at a position of an array of this many.
    itemOf : Int -> Int -> r -> Result Problem r


{-| Why a value cannot be read: the way to the place, such as `links[2].url`, and what is wrong there.
-}
type alias Problem =
    Host.Problem


{-| What is wrong with the value itself.
-}
problem : String -> Problem
problem reason =
    Problem "" reason


{-| The way and the reason: `links[2].url: expected a string`.
-}
problemToString : Problem -> String
problemToString (Problem path reason) =
    if path == "" then
        reason

    else if String.startsWith "." path then
        String.dropLeft 1 path ++ ": " ++ reason

    else
        path ++ ": " ++ reason


inside : String -> Problem -> Problem
inside way (Problem path reason) =
    Problem (way ++ path) reason


atItem : Int -> Problem -> Problem
atItem i =
    inside ("[" ++ String.fromInt i ++ "]")


atField : String -> Problem -> Problem
atField name =
    if name /= "" && String.all (\c -> Char.isAlphaNum c || c == '_' || c == '-' || c == '$') name then
        inside ("." ++ name)

    else
        inside ("[\"" ++ name ++ "\"]")



-- INSTANCES OF YOUR OWN


{-| Write a value as another one.

    type Url
        = Url String

    instance Encode Url where
        encode =
            Codec.via (\(Url text) -> text)

-}
via : (Encode b, Writer w) => (a -> b) -> a -> w -> w
via f a to =
    encode (f a) to


{-| Read another value and check it.

    instance Decode Url where
        decode =
            Codec.check
                (\text ->
                    if String.startsWith "https://" text then
                        Ok (Url text)

                    else
                        Err "expected https://"
                )

-}
check : (Decode a, Reader r) => (a -> Result String b) -> r -> Result Problem b
check f from =
    case decode from of
        Ok a ->
            case f a of
                Ok b ->
                    Ok b

                Err reason ->
                    Err (problem reason)

        Err why ->
            Err why



-- INSTANCES


instance Encode Int where
    encode =
        writeInt


instance Decode Int where
    decode =
        readInt


instance Encode Float where
    encode =
        writeFloat


instance Decode Float where
    decode =
        readFloat


instance Encode Bool where
    encode =
        writeBool


instance Decode Bool where
    decode =
        readBool


instance Encode String where
    encode =
        writeString

    encodeEntries =
        writeEntries


instance Decode String where
    decode =
        readString

    decodeEntries =
        readEntries


instance Encode Char where
    encode c to =
        writeString (String.fromChar c) to


instance Decode Char where
    decode from =
        case readString from of
            Ok text ->
                case String.uncons text of
                    Just ( c, "" ) ->
                        Ok c

                    _ ->
                        Err (problem "expected a string of one character")

            Err why ->
                Err why


instance Encode a => Encode (Maybe a) where
    encode a to =
        case a of
            Just b ->
                encode b to

            Nothing ->
                writeNull to


instance Decode a => Decode (Maybe a) where
    decode from =
        if readNull from then
            Ok Nothing

        else
            case decode from of
                Ok a ->
                    Ok (Just a)

                Err why ->
                    Err why

    absent =
        Just Nothing


instance Encode a => Encode (List a) where
    encode =
        writeList


instance Decode a => Decode (List a) where
    decode =
        readList


instance Encode a => Encode (Set a) where
    encode set to =
        writeList (Set.toList set) to


instance (Ord a, Decode a) => Decode (Set a) where
    decode from =
        Result.map Set.fromList (readList from)


instance (Encode k, Encode v) => Encode (Dict k v) where
    encode dict to =
        encodeEntries (Dict.toList dict) to


instance (Ord k, Decode k, Decode v) => Decode (Dict k v) where
    decode from =
        Result.map Dict.fromList (decodeEntries from)


writeList : (Encode a, Writer w) => List a -> w -> w
writeList list to =
    case list of
        [] ->
            endList (startList 0 to)

        first :: rest ->
            writeItems rest (encode first (nextItem True (startList (List.length list) to)))


writeItems : (Encode a, Writer w) => List a -> w -> w
writeItems list to =
    case list of
        [] ->
            endList to

        first :: rest ->
            writeItems rest (encode first (nextItem False to))


readList : (Decode a, Reader r) => r -> Result Problem (List a)
readList from =
    foldItems
        (\i one done ->
            case decode one of
                Ok a ->
                    Ok (List.push a done)

                Err why ->
                    Err (atItem i why)
        )
        []
        from


{-| Write an object whose names are not known before, in the order of the list.
-}
writeEntries : (Encode a, Writer w) => List ( String, a ) -> w -> w
writeEntries entries to =
    writeFrom True entries (startObject (List.length entries) to)


writeFrom : (Encode a, Writer w) => Bool -> List ( String, a ) -> w -> w
writeFrom first entries to =
    case entries of
        [] ->
            endObject to

        ( name, value ) :: rest ->
            writeFrom False rest (encode value (nextField first name to))


{-| Read an object whose names are not known before.
-}
readEntries : (Decode a, Reader r) => r -> Result Problem (List ( String, a ))
readEntries from =
    foldFields
        (\name one done ->
            case decode one of
                Ok a ->
                    Ok (List.push ( name, a ) done)

                Err why ->
                    Err (atField name why)
        )
        []
        from



-- WHAT DERIVING IS MADE OF: THE COMPILER CALLS THESE


{-| -}
startRecord : Writer w => Int -> w -> w
startRecord =
    startObject


{-| -}
writeField : (Encode a, Writer w) => Bool -> String -> a -> w -> w
writeField first name value to =
    encode value (nextField first name to)


{-| -}
endRecord : Writer w => w -> w
endRecord =
    endObject


{-| -}
startTuple : Writer w => Int -> w -> w
startTuple =
    startList


{-| -}
writePart : (Encode a, Writer w) => Bool -> a -> w -> w
writePart first value to =
    encode value (nextItem first to)


{-| -}
endTuple : Writer w => w -> w
endTuple =
    endList


{-| -}
writeUnit : Writer w => w -> w
writeUnit =
    writeNull


{-| A constructor without values.
-}
writeTag : Writer w => String -> w -> w
writeTag =
    writeString


{-| A constructor with so many values.
-}
startTag : Writer w => String -> Int -> w -> w
startTag name count to =
    if count == 1 then
        nextField True name (startObject 1 to)

    else
        startList count (nextField True name (startObject 1 to))


{-| -}
writeArgument : (Encode a, Writer w) => Int -> Int -> a -> w -> w
writeArgument i count value to =
    if count == 1 then
        encode value to

    else
        encode value (nextItem (i == 0) to)


{-| -}
endTag : Writer w => Int -> w -> w
endTag count to =
    if count == 1 then
        endObject to

    else
        endObject (endList to)


{-| -}
field : (Decode a, Reader r) => String -> r -> Result Problem a
field name from =
    case findField name from of
        Just value ->
            case decode value of
                Ok a ->
                    Ok a

                Err why ->
                    Err (atField name why)

        Nothing ->
            case readObject from of
                Ok _ ->
                    case absent of
                        Just a ->
                            Ok a

                        Nothing ->
                            Err (problem ("expected a field \"" ++ name ++ "\""))

                Err why ->
                    Err why


{-| -}
isRecord : Reader r => r -> Result Problem ()
isRecord =
    readObject


{-| -}
readUnit : Reader r => r -> Result Problem ()
readUnit from =
    if readNull from then
        Ok ()

    else
        Err (problem "expected null")


{-| The name of a constructor, and what it holds.
-}
readTag : Reader r => r -> ( String, Maybe r )
readTag from =
    case onlyField from of
        Just ( name, value ) ->
            ( name, Just value )

        Nothing ->
            case readString from of
                Ok name ->
                    ( name, Nothing )

                Err _ ->
                    ( "", Nothing )


{-| A constructor without values has none.
-}
bareTag : Reader r => ( String, Maybe r ) -> Result Problem ()
bareTag ( name, value ) =
    case value of
        Just _ ->
            Err (atField name (problem "expected no value"))

        Nothing ->
            Ok ()


{-| -}
part : (Decode a, Reader r) => Int -> Int -> r -> Result Problem a
part i count from =
    case itemOf i count from of
        Ok one ->
            case decode one of
                Ok a ->
                    Ok a

                Err why ->
                    Err (atItem i why)

        Err why ->
            Err why


{-| -}
argument : (Decode a, Reader r) => String -> Int -> Int -> ( String, Maybe r ) -> Result Problem a
argument name i count ( _, value ) =
    case value of
        Just from ->
            if count == 1 then
                case decode from of
                    Ok a ->
                        Ok a

                    Err why ->
                        Err (atField name why)

            else
                case part i count from of
                    Ok a ->
                        Ok a

                    Err why ->
                        Err (atField name why)

        Nothing ->
            Err (problem ("expected an object with the field \"" ++ name ++ "\""))


{-| None of the constructors, whose names these are.
-}
noTag : Reader r => String -> r -> Result Problem a
noTag names _ =
    Err (problem ("expected one of " ++ names))
