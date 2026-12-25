module Sqlite.Encode exposing (Value, string, int, float, bool, bytes, null, maybe)

{-| Values for a statement: see `Sqlite.query`.

@docs Value, string, int, float, bool, bytes, null, maybe

-}

import Basics exposing (..)
import Host exposing (Sql(..))
import Maybe exposing (Maybe(..))
import String exposing (String)


{-| -}
type alias Value =
    Sql


{-| -}
string : String -> Value
string =
    SqlText


{-| -}
int : Int -> Value
int =
    SqlInt


{-| Not a number is `null` to SQLite.
-}
float : Float -> Value
float =
    SqlFloat


{-| SQLite has no type for this: 1 is `True` and 0 `False`.
-}
bool : Bool -> Value
bool b =
    SqlInt
        (if b then
            1

         else
            0
        )


{-| -}
bytes : Host.Bytes -> Value
bytes (Host.Bytes text) =
    SqlBytes text


{-| -}
null : Value
null =
    SqlNull


{-| `Nothing` is `null`.

    maybe string link.note

-}
maybe : (a -> Value) -> Maybe a -> Value
maybe encode value =
    case value of
        Just a ->
            encode a

        Nothing ->
            SqlNull
