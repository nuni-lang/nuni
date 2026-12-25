module String exposing
  ( String
  , isEmpty, length, reverse, repeat, replace
  , append, concat, split, join, words, lines
  , slice, left, right, dropLeft, dropRight
  , contains, startsWith, endsWith, indexes, indices
  , toInt, fromInt
  , toFloat, fromFloat
  , fromChar, cons, uncons
  , toList, fromList
  , toUpper, toLower, pad, padLeft, padRight, trim, trimLeft, trimRight
  , map, filter, foldl, foldr, any, all
  )

{-| A built-in representation for efficient string manipulation. String literals
are enclosed in `"double quotes"`. Strings are *not* lists of characters.

# Strings
@docs String, isEmpty, length, reverse, repeat, replace

# Building and Splitting
@docs append, concat, split, join, words, lines

# Get Substrings
@docs slice, left, right, dropLeft, dropRight

# Check for Substrings
@docs contains, startsWith, endsWith, indexes, indices

# Int Conversions
@docs toInt, fromInt

# Float Conversions
@docs toFloat, fromFloat

# Char Conversions
@docs fromChar, cons, uncons

# List Conversions
@docs toList, fromList

# Formatting
Cosmetic operations such as padding with extra characters or trimming whitespace.

@docs toUpper, toLower, pad, padLeft, padRight, trim, trimLeft, trimRight

# Higher-Order Functions
@docs map, filter, foldl, foldr, any, all
-}

import Elm.Kernel.Basics
import Basics exposing (..)
import Char exposing (Char)
import Elm.Kernel.String
import List exposing ((::))
import Maybe exposing (Maybe(..))



-- STRINGS


{-| A `String` is a chunk of text:

    "Hello!"
    "How are you?"
    "🙈🙉🙊"

    -- strings with escape characters
    "this\n\t\"that\""
    "\u{1F648}\u{1F649}\u{1F64A}" -- "🙈🙉🙊"

    -- multiline strings
    """Triple double quotes let you
    create "multiline strings" which
    can have unescaped quotes and newlines.
    """

A `String` can represent any sequence of [unicode characters][u]. You can use
the unicode escapes from `\u{0000}` to `\u{10FFFF}` to represent characters
by their code point. You can also include the unicode characters directly.
Using the escapes can be better if you need one of the many whitespace
characters with different widths.

[u]: https://en.wikipedia.org/wiki/Unicode

**Note:** JavaScript lets you use double quotes and single quotes interchangably.
This is not true in Elm. You must use double quotes for a `String`, and you must
use single quotes for a [`Char`](Char#Char).
-}
type String = String -- NOTE: The compiler provides the real implementation.


instance Eq String where
  eq =
    Elm.Kernel.Basics.eq


instance Ord String where
  compare =
    Elm.Kernel.Basics.compare


instance Append String where
  append =
    Elm.Kernel.Basics.append


{-| Determine if a string is empty.

    isEmpty "" == True
    isEmpty "the world" == False
-}
isEmpty : String -> Bool
isEmpty string =
  string == ""


{-| Get the length of a string.

    length "innumerable" == 11
    length "" == 0

-}
length : String -> Int
length =
  Elm.Kernel.String.length


{-| Reverse a string.

    reverse "stressed" == "desserts"
-}
reverse : String -> String
reverse string =
  foldr (\c acc -> push acc c) "" string


{-| Repeat a string *n* times.

    repeat 3 "ha" == "hahaha"
-}
repeat : Int -> String -> String
repeat =
  Elm.Kernel.String.repeat


{-| Replace all occurrences of some substring.

    replace "." "-" "Json.Decode.succeed" == "Json-Decode-succeed"
    replace "," "/" "a,b,c,d,e"           == "a/b/c/d/e"

**Note:** If you need more advanced replacements, check out the
[`elm/parser`][parser] or [`elm/regex`][regex] package.

[parser]: /packages/elm/parser/latest
[regex]: /packages/elm/regex/latest
-}
replace : String -> String -> String -> String
replace before after string =
  join after (split before string)



-- BUILDING AND SPLITTING


{-| Append two strings. You can also use [the `(++)` operator](Basics#++)
to do this.

    append "butter" "fly" == "butterfly"
-}
append : String -> String -> String
append a b =
  a ++ b


{-| Concatenate many strings into one.

    concat ["never","the","less"] == "nevertheless"
-}
concat : List String -> String
concat chunks =
  join "" chunks


{-| Split a string using a given separator.

    split "," "cat,dog,cow"        == ["cat","dog","cow"]
    split "/" "home/evan/Desktop/" == ["home","evan","Desktop", ""]

-}
split : String -> String -> List String
split =
  Elm.Kernel.String.split


{-| Put many strings together with a given separator.

    join "a" ["H","w","ii","n"]        == "Hawaiian"
    join " " ["cat","dog","cow"]       == "cat dog cow"
    join "/" ["home","evan","Desktop"] == "home/evan/Desktop"
-}
join : String -> List String -> String
join =
  Elm.Kernel.String.join


appendMany : String -> String -> String -> List String -> String
appendMany =
  Elm.Kernel.String.appendMany


{-| Break a string into words, splitting on chunks of whitespace.

    words "How are \t you? \n Good?" == ["How","are","you?","Good?"]
-}
words : String -> List String
words string =
  -- Even an empty or whitespace-only string gives one empty word.
  wordsFrom string (skipSpaces string 0) (byteLength string)


wordsFrom : String -> Int -> Int -> List String
wordsFrom string start end =
  let
    stop = wordEnd string start
    word = piece string start stop
    next = skipSpaces string stop
  in
  if next == end then
    [word]
  else
    word :: wordsFrom string next end


{-| Break a string into lines, splitting on newlines.

    lines "How are you?\nGood?" == ["How are you?", "Good?"]
-}
lines : String -> List String
lines =
  Elm.Kernel.String.lines



-- SUBSTRINGS


{-| Take a substring given a start and end index. Negative indexes
are taken starting from the *end* of the list.

    slice  7  9 "snakes on a plane!" == "on"
    slice  0  6 "snakes on a plane!" == "snakes"
    slice  0 -7 "snakes on a plane!" == "snakes on a"
    slice -6 -1 "snakes on a plane!" == "plane"
-}
slice : Int -> Int -> String -> String
slice =
  Elm.Kernel.String.slice


{-| Take *n* characters from the left side of a string.

    left 2 "Mulder" == "Mu"
-}
left : Int -> String -> String
left n string =
  if n < 1 then
    ""
  else
    slice 0 n string


{-| Take *n* characters from the right side of a string.

    right 2 "Scully" == "ly"
-}
right : Int -> String -> String
right n string =
  if n < 1 then
    ""
  else
    slice -n (byteLength string) string


{-| Drop *n* characters from the left side of a string.

    dropLeft 2 "The Lone Gunmen" == "e Lone Gunmen"
-}
dropLeft : Int -> String -> String
dropLeft n string =
  if n < 1 then
    string
  else
    slice n (byteLength string) string


{-| Drop *n* characters from the right side of a string.

    dropRight 2 "Cigarette Smoking Man" == "Cigarette Smoking M"
-}
dropRight : Int -> String -> String
dropRight n string =
  if n < 1 then
    string
  else
    slice 0 -n string



-- DETECT SUBSTRINGS


{-| See if the second string contains the first one.

    contains "the" "theory" == True
    contains "hat" "theory" == False
    contains "THE" "theory" == False

-}
contains : String -> String -> Bool
contains =
  Elm.Kernel.String.contains


{-| See if the second string starts with the first one.

    startsWith "the" "theory" == True
    startsWith "ory" "theory" == False
-}
startsWith : String -> String -> Bool
startsWith =
  Elm.Kernel.String.startsWith


{-| See if the second string ends with the first one.

    endsWith "the" "theory" == False
    endsWith "ory" "theory" == True
-}
endsWith : String -> String -> Bool
endsWith =
  Elm.Kernel.String.endsWith


{-| Get all of the indexes for a substring in another string.

    indexes "i" "Mississippi"   == [1,4,7,10]
    indexes "ss" "Mississippi"  == [2,5]
    indexes "needle" "haystack" == []
-}
indexes : String -> String -> List Int
indexes =
  Elm.Kernel.String.indexes


{-| Alias for `indexes`. -}
indices : String -> String -> List Int
indices =
  Elm.Kernel.String.indexes



-- FORMATTING


{-| Convert a string to all upper case. Useful for case-insensitive comparisons
and VIRTUAL YELLING.

    toUpper "skinner" == "SKINNER"
-}
toUpper : String -> String
toUpper =
  Elm.Kernel.String.toUpper


{-| Convert a string to all lower case. Useful for case-insensitive comparisons.

    toLower "X-FILES" == "x-files"
-}
toLower : String -> String
toLower =
  Elm.Kernel.String.toLower


{-| Pad a string on both sides until it has a given length.

    pad 5 ' ' "1"   == "  1  "
    pad 5 ' ' "11"  == "  11 "
    pad 5 ' ' "121" == " 121 "
-}
pad : Int -> Char -> String -> String
pad n char string =
  let
    extra =
      max 0 n - length string
  in
    if extra <= 0 then
      string
    else
      repeat (extra - extra // 2) (fromChar char) ++ string ++ repeat (extra // 2) (fromChar char)


{-| Pad a string on the left until it has a given length.

    padLeft 5 '.' "1"   == "....1"
    padLeft 5 '.' "11"  == "...11"
    padLeft 5 '.' "121" == "..121"
-}
padLeft : Int -> Char -> String -> String
padLeft n char string =
  repeat (max 0 n - length string) (fromChar char) ++ string


{-| Pad a string on the right until it has a given length.

    padRight 5 '.' "1"   == "1...."
    padRight 5 '.' "11"  == "11..."
    padRight 5 '.' "121" == "121.."
-}
padRight : Int -> Char -> String -> String
padRight n char string =
  string ++ repeat (max 0 n - length string) (fromChar char)


{-| Get rid of whitespace on both sides of a string.

    trim "  hats  \n" == "hats"
-}
trim : String -> String
trim =
  Elm.Kernel.String.trim


{-| Get rid of whitespace on the left of a string.

    trimLeft "  hats  \n" == "hats  \n"
-}
trimLeft : String -> String
trimLeft =
  Elm.Kernel.String.trimLeft


{-| Get rid of whitespace on the right of a string.

    trimRight "  hats  \n" == "  hats"
-}
trimRight : String -> String
trimRight =
  Elm.Kernel.String.trimRight



-- INT CONVERSIONS


{-| Try to convert a string into an int, failing on improperly formatted strings.

    String.toInt "123" == Just 123
    String.toInt "-42" == Just -42
    String.toInt "3.1" == Nothing
    String.toInt "31a" == Nothing
    String.toInt "9223372036854775808" == Nothing

Values outside the signed 64-bit range return `Nothing`.

If you are extracting a number from some raw user input, you will typically
want to use [`Maybe.withDefault`](Maybe#withDefault) to handle bad data:

    Maybe.withDefault 0 (String.toInt "42") == 42
    Maybe.withDefault 0 (String.toInt "ab") == 0
-}
toInt : String -> Maybe Int
toInt =
  Elm.Kernel.String.toInt


{-| Convert an `Int` to a `String`.

    String.fromInt 123 == "123"
    String.fromInt -42 == "-42"

Check out [`Debug.toString`](Debug#toString) to convert *any* value to a string
for debugging purposes.
-}
fromInt : Int -> String
fromInt =
  Elm.Kernel.String.fromInt



-- FLOAT CONVERSIONS


{-| Try to convert a string into a float, failing on improperly formatted strings.

    String.toFloat "123" == Just 123.0
    String.toFloat "-42" == Just -42.0
    String.toFloat "3.1" == Just 3.1
    String.toFloat "31a" == Nothing

Accepts decimal notation with an optional exponent, plus `Infinity`,
`+Infinity`, `-Infinity`, and `NaN`.

If you are extracting a number from some raw user input, you will typically
want to use [`Maybe.withDefault`](Maybe#withDefault) to handle bad data:

    Maybe.withDefault 0 (String.toFloat "42.5") == 42.5
    Maybe.withDefault 0 (String.toFloat "cats") == 0
-}
toFloat : String -> Maybe Float
toFloat =
  Elm.Kernel.String.toFloat


{-| Convert a `Float` to a `String`.

    String.fromFloat 123 == "123"
    String.fromFloat -42 == "-42"
    String.fromFloat 3.9 == "3.9"

Check out [`Debug.toString`](Debug#toString) to convert *any* value to a string
for debugging purposes.
-}
fromFloat : Float -> String
fromFloat =
  Elm.Kernel.String.fromFloat



-- LIST CONVERSIONS


{-| Convert a string to a list of characters.

    toList "abc" == ['a','b','c']
    toList "🙈🙉🙊" == ['🙈','🙉','🙊']
-}
toList : String -> List Char
toList string =
  toListFrom string 0 (byteLength string)


toListFrom : String -> Int -> Int -> List Char
toListFrom string i end =
  if i == end then
    []

  else
    let
      c = at string i
    in
    c :: toListFrom string (i + width c) end


{-| Convert a list of characters into a String. Can be useful if you
want to create a string primarily by consing, perhaps for decoding
something.

    fromList ['a','b','c'] == "abc"
    fromList ['🙈','🙉','🙊'] == "🙈🙉🙊"
-}
fromList : List Char -> String
fromList chars =
  List.foldl (\c acc -> push acc c) "" chars



-- CHAR CONVERSIONS


{-| Create a string from a given character.

    fromChar 'a' == "a"
-}
fromChar : Char -> String
fromChar char =
  push "" char


{-| Add a character to the beginning of a string.

    cons 'T' "he truth is out there" == "The truth is out there"
-}
cons : Char -> String -> String
cons char string =
  fromChar char ++ string


{-| Split a non-empty string into its head and tail. This lets you
pattern match on strings exactly as you would with lists.

    uncons "abc" == Just ('a',"bc")
    uncons ""    == Nothing
-}
uncons : String -> Maybe (Char, String)
uncons string =
  if isEmpty string then
    Nothing
  else
    Just (at string 0, dropLeft 1 string)


-- Only these private helpers use byte offsets. The loops start at a
-- boundary and advance or retreat one complete UTF-8 scalar at a time.
byteLength : String -> Int
byteLength =
  Elm.Kernel.String.byteLength


at : String -> Int -> Char
at =
  Elm.Kernel.String.at


width : Char -> Int
width =
  Elm.Kernel.String.width


previous : String -> Int -> Int
previous =
  Elm.Kernel.String.previous


skipSpaces : String -> Int -> Int
skipSpaces =
  Elm.Kernel.String.skipSpaces


wordEnd : String -> Int -> Int
wordEnd =
  Elm.Kernel.String.wordEnd


piece : String -> Int -> Int -> String
piece =
  Elm.Kernel.String.piece


push : String -> Char -> String
push =
  Elm.Kernel.String.push


-- HIGHER-ORDER FUNCTIONS


{-| Transform every character in a string

    map (\c -> if c == '/' then '.' else c) "a/b/c" == "a.b.c"
-}
map : (Char -> Char) -> String -> String
map f string =
  foldl (\c acc -> push acc (f c)) "" string


{-| Keep only the characters that pass the test.

    filter isDigit "R2-D2" == "22"
-}
filter : (Char -> Bool) -> String -> String
filter keep string =
  foldl (\c acc -> if keep c then push acc c else acc) "" string


{-| Reduce a string from the left.

    foldl cons "" "time" == "emit"
-}
foldl : (Char -> b -> b) -> b -> String -> b
foldl f acc string =
  foldLeft f string 0 (byteLength string) acc


foldLeft : (Char -> b -> b) -> String -> Int -> Int -> b -> b
foldLeft f string i end acc =
  if i == end then
    acc
  else
    let
      c = at string i
    in
    foldLeft f string (i + width c) end (f c acc)


{-| Reduce a string from the right.

    foldr cons "" "time" == "time"
-}
foldr : (Char -> b -> b) -> b -> String -> b
foldr f acc string =
  foldRight f string (byteLength string) acc


foldRight : (Char -> b -> b) -> String -> Int -> b -> b
foldRight f string i acc =
  if i == 0 then
    acc
  else
    let
      j = previous string i
    in
    foldRight f string j (f (at string j) acc)


{-| Determine whether *any* characters pass the test.

    any isDigit "90210" == True
    any isDigit "R2-D2" == True
    any isDigit "heart" == False
-}
any : (Char -> Bool) -> String -> Bool
any f string =
  search True f string 0 (byteLength string)


search : Bool -> (Char -> Bool) -> String -> Int -> Int -> Bool
search wanted f string i end =
  if i == end then
    not wanted
  else
    let
      c = at string i
    in
    if f c == wanted then
      wanted
    else
      search wanted f string (i + width c) end


{-| Determine whether *all* characters pass the test.

    all isDigit "90210" == True
    all isDigit "R2-D2" == False
    all isDigit "heart" == False
-}
all : (Char -> Bool) -> String -> Bool
all f string =
  search False f string 0 (byteLength string)
