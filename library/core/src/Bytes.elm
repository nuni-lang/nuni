module Bytes exposing
    ( Bytes, empty, fromString, toString, toStringLossy
    , width, get, slice, indexOf, append, concat, fromList, toList
    )

{-| Raw bytes, as a file or a connection has them.

@docs Bytes, empty, fromString, toString, toStringLossy, width, get, slice, indexOf, append, concat, fromList, toList

-}

import Basics exposing (..)
import Elm.Kernel.Bytes
import Elm.Kernel.String
import Host
import List exposing ((::))
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| A sequence of bytes.
-}
type alias Bytes =
    Host.Bytes


{-| No bytes.
-}
empty : Bytes
empty =
    Host.Bytes ""


{-| The UTF-8 bytes of a string.
-}
fromString : String -> Bytes
fromString =
    Host.Bytes


{-| The string some bytes are in UTF-8, if they are.
-}
toString : Bytes -> Maybe String
toString (Host.Bytes s) =
    if Elm.Kernel.Bytes.valid s == size s then
        Just s

    else
        Nothing


{-| The string some bytes are in UTF-8, with `�` for each byte that is not.
-}
toStringLossy : Bytes -> String
toStringLossy (Host.Bytes s) =
    Elm.Kernel.Bytes.mend s


size : String -> Int
size =
    Elm.Kernel.String.byteLength


{-| How many bytes there are.
-}
width : Bytes -> Int
width (Host.Bytes s) =
    size s


{-| The byte at an index, from 0 to 255.
-}
get : Int -> Bytes -> Maybe Int
get i (Host.Bytes s) =
    let
        byte =
            Elm.Kernel.Bytes.at s i
    in
    if byte < 0 then
        Nothing

    else
        Just byte


{-| The bytes from one index up to another. Indexes outside the bytes are moved to the nearest end.
-}
slice : Int -> Int -> Bytes -> Bytes
slice from to (Host.Bytes s) =
    Host.Bytes (Elm.Kernel.Bytes.slice s from to)


{-| Where some bytes first are in others, at an index or after it.

    indexOf (fromString "\n") 0 bytes

-}
indexOf : Bytes -> Int -> Bytes -> Maybe Int
indexOf (Host.Bytes sub) from (Host.Bytes s) =
    let
        at =
            Elm.Kernel.Bytes.find sub s from
    in
    if at < 0 then
        Nothing

    else
        Just at


{-| Some bytes, then others.
-}
append : Bytes -> Bytes -> Bytes
append (Host.Bytes a) (Host.Bytes b) =
    Host.Bytes (a ++ b)


{-| Many pieces as one.
-}
concat : List Bytes -> Bytes
concat pieces =
    Host.Bytes (String.concat (List.map (\(Host.Bytes s) -> s) pieces))


{-| Bytes of numbers, each taken modulo 256.
-}
fromList : List Int -> Bytes
fromList bytes =
    Host.Bytes (List.foldl (\byte s -> pushByte s byte) "" bytes)


pushByte : String -> Int -> String
pushByte =
    Elm.Kernel.Bytes.push


{-| Each byte as a number from 0 to 255.
-}
toList : Bytes -> List Int
toList (Host.Bytes s) =
    toListFrom s 0 (size s)


toListFrom : String -> Int -> Int -> List Int
toListFrom s i end =
    if i >= end then
        []

    else
        Elm.Kernel.Bytes.at s i :: toListFrom s (i + 1) end
