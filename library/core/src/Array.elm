module Array
    exposing
        ( Array
        , empty
        , isEmpty
        , length
        , initialize
        , repeat
        , fromList
        , get
        , set
        , push
        , toList
        , toIndexedList
        , foldr
        , foldl
        , filter
        , map
        , indexedMap
        , append
        , slice
        )

{-| Fast immutable arrays. The elements in an array must have the same type.

# Arrays
@docs Array

# Creation
@docs empty, initialize, repeat, fromList

# Query
@docs isEmpty, length, get

# Manipulate
@docs set, push, append, slice

# Lists
@docs toList, toIndexedList

# Transform
@docs map, indexedMap, foldl, foldr, filter
-}


import Basics exposing (..)
import Elm.Kernel.Array
import List exposing ((::))
import Maybe exposing (..)


{-| An immutable, zero-indexed sequence. Reads take constant time. Updates
reuse a uniquely owned buffer, so set takes constant time and push takes
amortized constant time. Updating a shared buffer copies its contents.
-}
type Array a = Array_elm_builtin a


-- Only these primitives create or inspect the opaque buffer. The constructor
-- above fixes the type's pointer layout and is never applied.
new : Int -> Array a
new =
    Elm.Kernel.Array.new


read : Array a -> Int -> a
read =
    Elm.Kernel.Array.get


write : Array a -> Int -> a -> Array a
write =
    Elm.Kernel.Array.set


snoc : Array a -> a -> Array a
snoc =
    Elm.Kernel.Array.push


{-| Return an empty array.

    length empty == 0
-}
empty : Array a
empty =
    new 0


{-| Determine if an array is empty.

    isEmpty empty == True
-}
isEmpty : Array a -> Bool
isEmpty array =
    length array == 0


{-| Return the length of an array.

    length (fromList [1,2,3]) == 3
-}
length : Array a -> Int
length =
    Elm.Kernel.Array.length


{-| Initialize an array. `initialize n f` creates an array of length `n` with
the element at index `i` initialized to the result of `(f i)`.

    initialize 4 identity    == fromList [0,1,2,3]
    initialize 4 (\n -> n*n) == fromList [0,1,4,9]
    initialize 4 (always 0)  == fromList [0,0,0,0]
-}
initialize : Int -> (Int -> a) -> Array a
initialize n f =
    if n <= 0 then
        empty
    else
        build f 0 n (new n)


build : (Int -> a) -> Int -> Int -> Array a -> Array a
build f i n acc =
    if i == n then
        acc
    else
        build f (i + 1) n (snoc acc (f i))


{-| Creates an array with a given length, filled with a default element.

    repeat 5 0     == fromList [0,0,0,0,0]
    repeat 3 "cat" == fromList ["cat","cat","cat"]

Notice that `repeat 3 x` is the same as `initialize 3 (always x)`.
-}
repeat : Int -> a -> Array a
repeat n value =
    initialize n (always value)


{-| Create an array from a `List`.
-}
fromList : List a -> Array a
fromList items =
    List.foldl push empty items


{-| Return `Just` the element at the index or `Nothing` if the index is out of
range.

    get  0 (fromList [0,1,2]) == Just 0
    get  2 (fromList [0,1,2]) == Just 2
    get  5 (fromList [0,1,2]) == Nothing
    get -1 (fromList [0,1,2]) == Nothing
-}
get : Int -> Array a -> Maybe a
get i array =
    if i < 0 || i >= length array then
        Nothing
    else
        Just (read array i)


{-| Set the element at a particular index. Returns an updated array.
If the index is out of range, the array is unaltered.

    set 1 7 (fromList [1,2,3]) == fromList [1,7,3]
-}
set : Int -> a -> Array a -> Array a
set i value array =
    if i < 0 || i >= length array then
        array
    else
        write array i value


{-| Push an element onto the end of an array.

    push 3 (fromList [1,2]) == fromList [1,2,3]
-}
push : a -> Array a -> Array a
push value array =
    snoc array value


{-| Create a list of elements from an array.

    toList (fromList [3,5,8]) == [3,5,8]
-}
toList : Array a -> List a
toList array =
    toListHelp array 0 (length array)


toListHelp : Array a -> Int -> Int -> List a
toListHelp array i n =
    if i == n then
        []
    else
        read array i :: toListHelp array (i + 1) n


{-| Create an indexed list from an array. Each element of the array will be
paired with its index.

    toIndexedList (fromList ["cat","dog"]) == [(0,"cat"), (1,"dog")]
-}
toIndexedList : Array a -> List ( Int, a )
toIndexedList array =
    indexed array 0 (length array)


indexed : Array a -> Int -> Int -> List (Int, a)
indexed array i n =
    if i == n then
        []
    else
        (i, read array i) :: indexed array (i + 1) n


{-| Reduce an array from the right. Read `foldr` as fold from the right.

    foldr (+) 0 (repeat 3 5) == 15
-}
foldr : (a -> b -> b) -> b -> Array a -> b
foldr f acc array =
    fold f array (length array - 1) -1 -1 acc


{-| Reduce an array from the left. Read `foldl` as fold from the left.

    foldl (::) [] (fromList [1,2,3]) == [3,2,1]
-}
foldl : (a -> b -> b) -> b -> Array a -> b
foldl f acc array =
    fold f array 0 (length array) 1 acc


fold : (a -> b -> b) -> Array a -> Int -> Int -> Int -> b -> b
fold f array i end step acc =
    if i == end then
        acc
    else
        fold f array (i + step) end step (f (read array i) acc)


{-| Keep elements that pass the test.

    filter isEven (fromList [1,2,3,4,5,6]) == (fromList [2,4,6])
-}
filter : (a -> Bool) -> Array a -> Array a
filter keep array =
    foldl (\x acc -> if keep x then push x acc else acc) empty array


{-| Apply a function on every element in an array.

    map sqrt (fromList [1,4,9]) == fromList [1,2,3]
-}
map : (a -> b) -> Array a -> Array b
map f array =
    initialize (length array) (\i -> f (read array i))


{-| Apply a function on every element with its index as first argument.

    indexedMap (*) (fromList [5,5,5]) == fromList [0,5,10]
-}
indexedMap : (Int -> a -> b) -> Array a -> Array b
indexedMap f array =
    initialize (length array) (\i -> f i (read array i))


{-| Append two arrays to a new one.

    append (repeat 2 42) (repeat 3 81) == fromList [42,42,81,81,81]
-}
append : Array a -> Array a -> Array a
append left right =
    if isEmpty left then
        right
    else
        foldl push left right


{-| Get a sub-section of an array: `(slice start end array)`. The `start` is a
zero-based index where we will start our slice. The `end` is a zero-based index
that indicates the end of the slice. The slice extracts up to but not including
`end`.

    slice  0  3 (fromList [0,1,2,3,4]) == fromList [0,1,2]
    slice  1  4 (fromList [0,1,2,3,4]) == fromList [1,2,3]

Both the `start` and `end` indexes can be negative, indicating an offset from
the end of the array.

    slice  1 -1 (fromList [0,1,2,3,4]) == fromList [1,2,3]
    slice -2  5 (fromList [0,1,2,3,4]) == fromList [3,4]

This makes it pretty easy to `pop` the last element off of an array:
`slice 0 -1 array`
-}
slice : Int -> Int -> Array a -> Array a
slice start end array =
    let
        n = length array
        offset i = if i < 0 then max 0 (n + i) else min n i
        first = offset start
        last = offset end
    in
    if first == 0 && last == n then
        array
    else
        initialize (last - first) (\i -> read array (first + i))


-- Specialized by the compiler for (==).
equal : Array a -> Array a -> Bool
equal left right =
    length left == length right && equalFrom left right 0 (length left)


equalFrom : Array a -> Array a -> Int -> Int -> Bool
equalFrom left right i n =
    if i == n then
        True
    else if read left i == read right i then
        equalFrom left right (i + 1) n
    else
        False
