module List exposing
  ( singleton, repeat, range, (::)
  , map, parallelMap, indexedMap, foldl, foldr, filter, filterMap
  , get, set, push
  , length, reverse, member, all, any, maximum, minimum, sum, product
  , append, concat, concatMap, intersperse, map2, map3, map4, map5
  , sort, sortBy, sortWith
  , isEmpty, head, tail, take, drop, partition, unzip
  )

{-| You can create a `List` in Elm with the `[1,2,3]` syntax, so lists are
used all over the place. This module has a bunch of functions to help you work
with them!

# Create
@docs singleton, repeat, range, (::)

# Transform
@docs map, parallelMap, indexedMap, foldl, foldr, filter, filterMap

# Indexing
@docs get, set, push

# Utilities
@docs length, reverse, member, all, any, maximum, minimum, sum, product

# Combine
@docs append, concat, concatMap, intersperse, map2, map3, map4, map5

# Sort
@docs sort, sortBy, sortWith

# Deconstruct
@docs isEmpty, head, tail, take, drop, partition, unzip

-}

import Elm.Kernel.Basics
import Basics exposing (..)
import Elm.Kernel.List
import Maybe exposing ( Maybe(..) )



infix right 5 (::) = cons



-- CLASSES


instance Eq a => Eq (List a) where
  eq =
    Elm.Kernel.Basics.eq


instance Ord a => Ord (List a) where
  compare =
    Elm.Kernel.Basics.compare


instance Append (List a) where
  append =
    Elm.Kernel.Basics.append



-- CREATE



{-| Create a list with only one element:

    singleton 1234 == [1234]
    singleton "hi" == ["hi"]
-}
singleton : a -> List a
singleton value =
  [value]


{-| Create a list with *n* copies of a value:

    repeat 3 (0,0) == [(0,0),(0,0),(0,0)]
-}
repeat : Int -> a -> List a
repeat n value =
  if n <= 0 then
    []

  else
    cons value (repeat (n - 1) value)


{-| Create a list of numbers, every element increasing by one.
You give the lowest and highest number that should be in the list.

    range 3 6 == [3, 4, 5, 6]
    range 3 3 == [3]
    range 6 3 == []
-}
range : Int -> Int -> List Int
range lo hi =
  if lo < hi then
    cons lo (range (lo + 1) hi)

  else if lo == hi then
    cons lo []

  else
    []


{-| Add an element to the front of a list.

    1 :: [2,3] == [1,2,3]
    1 :: [] == [1]

This operator is pronounced *cons* for historical reasons, but you can think
of it like pushing an entry onto a stack.
-}
cons : a -> List a -> List a
cons =
  Elm.Kernel.List.cons



-- TRANSFORM


{-| Apply a function to every element of a list.

    map sqrt [1,4,9] == [1,2,3]

    map not [True,False,True] == [False,True,False]

So `map func [ a, b, c ]` is the same as `[ func a, func b, func c ]`
-}
map : (a -> b) -> List a -> List b
map f xs =
  case xs of
    [] ->
      []

    x :: rest ->
      cons (f x) (map f rest)


{-| The same list as `map` gives, made on all cores.

    parallelMap checkModule modules

It pays when the function works for long on each element, as parsing a file does. For little work `map` is faster:
to share a list out and put the results together takes longer than a few thousand additions.

One inside another runs as `map` does, and so does one in a request of a server, whose requests share the cores already.
-}
parallelMap : (a -> b) -> List a -> List b
parallelMap f xs =
  let
    count =
      Elm.Kernel.List.parts (size xs) (part f xs)
  in
  if count == 0 then
    map f xs
  else
    gather 1 count (Elm.Kernel.List.part 0 ())


{-| What one core makes at a time: `count` elements, the first being number `start`. The runtime calls it, and knows
nothing of the type of the elements: so it gives them in a function.
-}
part : (a -> b) -> List a -> Int -> Int -> (() -> List b)
part f xs start count =
  let
    made =
      mapSome f count (drop start xs)
  in
  \_ -> made


mapSome : (a -> b) -> Int -> List a -> List b
mapSome f count xs =
  if count <= 0 then
    []
  else
    case xs of
      [] ->
        []

      x :: rest ->
        cons (f x) (mapSome f (count - 1) rest)


gather : Int -> Int -> List a -> List a
gather i count made =
  if i >= count then
    made
  else
    gather (i + 1) count (append made (Elm.Kernel.List.part i ()))


{-| Same as `map` but the function is also applied to the index of each
element (starting at zero).

    indexedMap Tuple.pair ["Tom","Sue","Bob"] == [ (0,"Tom"), (1,"Sue"), (2,"Bob") ]
-}
indexedMap : (Int -> a -> b) -> List a -> List b
indexedMap f xs =
  indexedMapHelp f 0 xs


indexedMapHelp : (Int -> a -> b) -> Int -> List a -> List b
indexedMapHelp f i xs =
  case xs of
    [] ->
      []

    x :: rest ->
      cons (f i x) (indexedMapHelp f (i + 1) rest)


{-| Reduce a list from the left.

    foldl (+)  0  [1,2,3] == 6
    foldl (::) [] [1,2,3] == [3,2,1]

So `foldl step state [1,2,3]` is like saying:

    state
      |> step 1
      |> step 2
      |> step 3
-}
foldl : (a -> b -> b) -> b -> List a -> b
foldl func acc list =
  case list of
    [] ->
      acc

    x :: xs ->
      foldl func (func x acc) xs


{-| Reduce a list from the right.

    foldr (+)  0  [1,2,3] == 6
    foldr (::) [] [1,2,3] == [1,2,3]

So `foldr step state [1,2,3]` is like saying:

    state
      |> step 3
      |> step 2
      |> step 1
-}
foldr : (a -> b -> b) -> b -> List a -> b
foldr fn acc ls =
  foldl fn acc (reverse ls)


{-| Keep elements that satisfy the test.

    filter isEven [1,2,3,4,5,6] == [2,4,6]
-}
filter : (a -> Bool) -> List a -> List a
filter isGood list =
  case list of
    [] ->
      []

    x :: xs ->
      if isGood x then
        cons x (filter isGood xs)
      else
        filter isGood xs


{-| Filter out certain values. For example, maybe you have a bunch of strings
from an untrusted source and you want to turn them into numbers:

    numbers : List Int
    numbers =
      filterMap String.toInt ["3", "hi", "12", "4th", "May"]

    -- numbers == [3, 12]

-}
filterMap : (a -> Maybe b) -> List a -> List b
filterMap f xs =
  case xs of
    [] ->
      []

    x :: rest ->
      case f x of
        Just y ->
          cons y (filterMap f rest)

        Nothing ->
          filterMap f rest


-- INDEXING


-- The kernel operations take the list first. Only read or write a position
-- after checking it against the size of the existing list.
size : List a -> Int
size =
  Elm.Kernel.List.size


at : List a -> Int -> a
at =
  Elm.Kernel.List.at


put : List a -> Int -> a -> List a
put =
  Elm.Kernel.List.put


snoc : List a -> a -> List a
snoc =
  Elm.Kernel.List.push


{-| Read an element by its zero-based index. An index outside the list
gives `Nothing`.

    get 1 ["a","b"] == Just "b"
    get 2 ["a","b"] == Nothing
-}
get : Int -> List a -> Maybe a
get i xs =
  if i < 0 || i >= size xs then
    Nothing
  else
    Just (at xs i)


{-| Replace the element at a zero-based index. An index outside the list
leaves it unchanged.

    set 1 "c" ["a","b"] == ["a","c"]
    set 2 "c" ["a","b"] == ["a","b"]
-}
set : Int -> a -> List a -> List a
set i value xs =
  if i < 0 || i >= size xs then
    xs
  else
    put xs i value


{-| Add one element at the end of a list.

    push 3 [1,2] == [1,2,3]
    push 1 [] == [1]
-}
push : a -> List a -> List a
push value xs =
  snoc xs value



-- UTILITIES


{-| Determine the length of a list.

    length [1,2,3] == 3
-}
length : List a -> Int
length xs =
  foldl (\_ i -> i + 1) 0 xs


{-| Reverse a list.

    reverse [1,2,3,4] == [4,3,2,1]
-}
reverse : List a -> List a
reverse list =
  foldl cons [] list


{-| Figure out whether a list contains a value.

    member 9 [1,2,3,4] == False
    member 4 [1,2,3,4] == True
-}
member : Eq a => a -> List a -> Bool
member x xs =
  any (\a -> a == x) xs


{-| Determine if all elements satisfy some test.

    all isEven [2,4] == True
    all isEven [2,3] == False
    all isEven [] == True
-}
all : (a -> Bool) -> List a -> Bool
all isOkay list =
  not (any (not << isOkay) list)


{-| Determine if any elements satisfy some test.

    any isEven [2,3] == True
    any isEven [1,3] == False
    any isEven [] == False
-}
any : (a -> Bool) -> List a -> Bool
any isOkay list =
  case list of
    [] ->
      False

    x :: xs ->
      -- note: (isOkay x || any isOkay xs) would not get TCO
      if isOkay x then
        True

      else
        any isOkay xs


{-| Find the maximum element in a non-empty list.

    maximum [1,4,2] == Just 4
    maximum []      == Nothing
-}
maximum : Ord a => List a -> Maybe a
maximum list =
  case list of
    x :: xs ->
      Just (foldl max x xs)

    _ ->
      Nothing


{-| Find the minimum element in a non-empty list.

    minimum [3,2,1] == Just 1
    minimum []      == Nothing
-}
minimum : Ord a => List a -> Maybe a
minimum list =
  case list of
    x :: xs ->
      Just (foldl min x xs)

    _ ->
      Nothing


{-| Get the sum of the list elements.

    sum [1,2,3] == 6
    sum [1,1,1] == 3
    sum []      == 0

-}
sum : Num a => List a -> a
sum numbers =
  foldl (+) 0 numbers


{-| Get the product of the list elements.

    product [2,2,2] == 8
    product [3,3,3] == 27
    product []      == 1

-}
product : Num a => List a -> a
product numbers =
  foldl (*) 1 numbers



-- COMBINE


{-| Put two lists together.

    append [1,1,2] [3,5,8] == [1,1,2,3,5,8]
    append ['a','b'] ['c'] == ['a','b','c']

You can also use [the `(++)` operator](Basics#++) to append lists.
-}
append : List a -> List a -> List a
append xs ys =
  case ys of
    [] ->
      xs

    _ ->
      appendHelp xs ys


appendHelp : List a -> List a -> List a
appendHelp xs ys =
  case xs of
    [] ->
      ys

    x :: rest ->
      cons x (appendHelp rest ys)


{-| Concatenate a bunch of lists into a single list:

    concat [[1,2],[3],[4,5]] == [1,2,3,4,5]
-}
concat : List (List a) -> List a
concat lists =
  concatHelp identity [] lists


{-| Map a given function onto a list and flatten the resulting lists.

    concatMap f xs == concat (map f xs)
-}
concatMap : (a -> List b) -> List a -> List b
concatMap f list =
  concatHelp f [] list


concatHelp : (a -> List b) -> List b -> List a -> List b
concatHelp f current remaining =
  case current of
    y :: ys ->
      cons y (concatHelp f ys remaining)

    [] ->
      case remaining of
        [] ->
          []

        x :: xs ->
          concatHelp f (f x) xs


{-| Places the given value between all members of the given list.

    intersperse "on" ["turtles","turtles","turtles"] == ["turtles","on","turtles","on","turtles"]
-}
intersperse : a -> List a -> List a
intersperse sep xs =
  intersperseHelp sep True xs


intersperseHelp : a -> Bool -> List a -> List a
intersperseHelp sep emitValue xs =
  case xs of
    [] ->
      []

    x :: rest ->
      if emitValue then
        cons x (intersperseHelp sep False rest)
      else
        cons sep (intersperseHelp sep True xs)


{-| Combine two lists, combining them with the given function.
If one list is longer, the extra elements are dropped.

    totals : List Int -> List Int -> List Int
    totals xs ys =
      List.map2 (+) xs ys

    -- totals [1,2,3] [4,5,6] == [5,7,9]

    pairs : List a -> List b -> List (a,b)
    pairs xs ys =
      List.map2 Tuple.pair xs ys

    -- pairs ["alice","bob","chuck"] [2,5,7,8]
    --   == [("alice",2),("bob",5),("chuck",7)]

-}
map2 : (a -> b -> result) -> List a -> List b -> List result
map2 f listA listB =
  case ( listA, listB ) of
    ( a :: restA, b :: restB ) ->
      cons (f a b) (map2 f restA restB)

    _ ->
      []


{-|-}
map3 : (a -> b -> c -> result) -> List a -> List b -> List c -> List result
map3 f listA listB listC =
  case ( listA, listB, listC ) of
    ( a :: restA, b :: restB, c :: restC ) ->
      cons (f a b c) (map3 f restA restB restC)

    _ ->
      []


{-|-}
map4 : (a -> b -> c -> d -> result) -> List a -> List b -> List c -> List d -> List result
map4 f listA listB listC listD =
  case ( listA, listB, ( listC, listD ) ) of
    ( a :: restA, b :: restB, ( c :: restC, d :: restD ) ) ->
      cons (f a b c d) (map4 f restA restB restC restD)

    _ ->
      []


{-|-}
map5 : (a -> b -> c -> d -> e -> result) -> List a -> List b -> List c -> List d -> List e -> List result
map5 f listA listB listC listD listE =
  case ( listA, listB, ( listC, listD, listE ) ) of
    ( a :: restA, b :: restB, ( c :: restC, d :: restD, e :: restE ) ) ->
      cons (f a b c d e) (map5 f restA restB restC restD restE)

    _ ->
      []



-- SORT


{-| Sort values from lowest to highest

    sort [3,1,5] == [1,3,5]
-}
sort : Ord a => List a -> List a
sort xs =
  sortBy identity xs


{-| Sort values by a derived property.

    alice = { name="Alice", height=1.62 }
    bob   = { name="Bob"  , height=1.85 }
    chuck = { name="Chuck", height=1.76 }

    sortBy .name   [chuck,alice,bob] == [alice,bob,chuck]
    sortBy .height [chuck,alice,bob] == [alice,chuck,bob]

    sortBy String.length ["mouse","cat"] == ["cat","mouse"]
-}
sortBy : Ord b => (a -> b) -> List a -> List a
sortBy key xs =
  sortWith (\a b -> compare (key a) (key b)) xs


{-| Sort values with a custom comparison function. Elements that compare
equal keep their original order.

    sortWith flippedComparison [1,2,3,4,5] == [5,4,3,2,1]

    flippedComparison a b =
        case compare a b of
          LT -> GT
          EQ -> EQ
          GT -> LT

This is also the most general sort function, allowing you
to define any other: `sort == sortWith compare`
-}
sortWith : (a -> a -> Order) -> List a -> List a
sortWith cmp xs =
  case xs of
    x :: y :: rest ->
      case cmp x y of
        GT ->
          if descending cmp y rest then
            reverse xs
          else
            startSort cmp xs

        _ ->
          if ordered cmp y rest then
            xs
          else
            startSort cmp xs

    _ ->
      xs


-- Only reverse a strictly decreasing list. Reversing a tie would lose stability.
descending : (a -> a -> Order) -> a -> List a -> Bool
descending cmp prev xs =
  case xs of
    [] ->
      True

    x :: rest ->
      case cmp prev x of
        GT ->
          descending cmp x rest

        _ ->
          False


startSort : (a -> a -> Order) -> List a -> List a
startSort cmp xs =
  mergeAll cmp (size xs) 4 (sortFour cmp xs)


ordered : (a -> a -> Order) -> a -> List a -> Bool
ordered cmp prev xs =
  case xs of
    [] ->
      True

    x :: rest ->
      case cmp prev x of
        GT ->
          False

        _ ->
          ordered cmp x rest


-- Walk the input once, even when it spans many blocks. Sort four adjacent
-- elements at a time with four rounds of compare-and-swap: (12,34), 23,
-- (12,34), 23. Swapping only adjacent elements on GT preserves ties.
sortFour : (a -> a -> Order) -> List a -> List a
sortFour cmp xs =
  case xs of
    a :: b :: c :: d :: rest ->
      let
        ( p, q ) = orderPair cmp a b
        ( r, s ) = orderPair cmp c d
        ( u, v ) = orderPair cmp q r
        ( w, x ) = orderPair cmp p u
        ( y, z ) = orderPair cmp v s
        ( l, m ) = orderPair cmp x y
      in
      cons w (cons l (cons m (cons z (sortFour cmp rest))))

    a :: b :: c :: [] ->
      let
        ( p, q ) = orderPair cmp a b
        ( r, s ) = orderPair cmp q c
        ( x, y ) = orderPair cmp p r
      in
      [x,y,s]

    a :: b :: [] ->
      let
        ( x, y ) = orderPair cmp a b
      in
      [x,y]

    _ ->
      xs


orderPair : (a -> a -> Order) -> a -> a -> ( a, a )
orderPair cmp x y =
  case cmp x y of
    GT ->
      ( y, x )

    _ ->
      ( x, y )


mergeAll : (a -> a -> Order) -> Int -> Int -> List a -> List a
mergeAll cmp n width xs =
  if width >= n then
    xs
  else
    mergeAll cmp n (2 * width) (mergePass cmp xs n width 0 width width (min n (2 * width)))


-- The unconsumed ranges are [i,mid) and [j,end). Emit the left item on
-- equality for stability. Even the last partial pair uses the same builder.
mergePass : (a -> a -> Order) -> List a -> Int -> Int -> Int -> Int -> Int -> Int -> List a
mergePass cmp xs n width i mid j end =
  if i == mid then
    if j < end then
      cons (at xs j) (mergePass cmp xs n width i mid (j + 1) end)
    else if end == n then
      []
    else
      let
        next = min n (end + width)
      in
      mergePass cmp xs n width end next next (min n (next + width))

  else if j == end then
    cons (at xs i) (mergePass cmp xs n width (i + 1) mid j end)

  else
    let
      x = at xs i
      y = at xs j
    in
    case cmp x y of
      GT ->
        cons y (mergePass cmp xs n width i mid (j + 1) end)

      _ ->
        cons x (mergePass cmp xs n width (i + 1) mid j end)



-- DECONSTRUCT


{-| Determine if a list is empty.

    isEmpty [] == True

**Note:** It is usually preferable to use a `case` to test this so you do not
forget to handle the `(x :: xs)` case as well!
-}
isEmpty : List a -> Bool
isEmpty xs =
  case xs of
    [] ->
      True

    _ ->
      False


{-| Extract the first element of a list.

    head [1,2,3] == Just 1
    head [] == Nothing

**Note:** It is usually preferable to use a `case` to deconstruct a `List`
because it gives you `(x :: xs)` and you can work with both subparts.
-}
head : List a -> Maybe a
head list =
  case list of
    x :: xs ->
      Just x

    [] ->
      Nothing


{-| Extract the rest of the list.

    tail [1,2,3] == Just [2,3]
    tail [] == Nothing

**Note:** It is usually preferable to use a `case` to deconstruct a `List`
because it gives you `(x :: xs)` and you can work with both subparts.
-}
tail : List a -> Maybe (List a)
tail list =
  case list of
    x :: xs ->
      Just xs

    [] ->
      Nothing


{-| Take the first *n* members of a list.

    take 2 [1,2,3,4] == [1,2]
-}
take : Int -> List a -> List a
take n list =
  if n <= 0 then
    []
  else
    case list of
      [] ->
        []

      x :: xs ->
        cons x (take (n - 1) xs)


{-| Drop the first *n* members of a list.

    drop 2 [1,2,3,4] == [3,4]
-}
drop : Int -> List a -> List a
drop n list =
  if n <= 0 then
    list

  else
    case list of
      [] ->
        list

      x :: xs ->
        drop (n-1) xs


{-| Partition a list based on some test. The first list contains all values
that satisfy the test, and the second list contains all the value that do not.

    partition (\x -> x < 3) [0,1,2,3,4,5] == ([0,1,2], [3,4,5])
    partition isEven        [0,1,2,3,4,5] == ([0,2,4], [1,3,5])
-}
partition : (a -> Bool) -> List a -> (List a, List a)
partition pred list =
  partitionHelp pred list [] []


-- Two output tails cannot share a single TRMC destination. Test each
-- element once in input order and restore order at the end.
partitionHelp : (a -> Bool) -> List a -> List a -> List a -> (List a, List a)
partitionHelp pred list yes no =
  case list of
    [] ->
      (reverse yes, reverse no)

    x :: xs ->
      if pred x then
        partitionHelp pred xs (cons x yes) no
      else
        partitionHelp pred xs yes (cons x no)


{-| Decompose a list of tuples into a tuple of lists.

    unzip [(0, True), (17, False), (1337, True)] == ([0,17,1337], [True,False,True])
-}
unzip : List (a,b) -> (List a, List b)
unzip pairs =
  unzipHelp pairs [] []


unzipHelp : List (a,b) -> List a -> List b -> (List a, List b)
unzipHelp pairs xs ys =
  case pairs of
    [] ->
      (reverse xs, reverse ys)

    (x,y) :: rest ->
      unzipHelp rest (cons x xs) (cons y ys)
