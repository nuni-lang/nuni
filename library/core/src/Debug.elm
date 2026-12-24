module Debug exposing
  ( toString
  , log
  , todo
  )

{-| Inspect values while developing an application.

# Debugging
@docs toString, log, todo
-}


import Array
import Basics exposing (Bool, always, (++))
import Dict
import Elm.Kernel.Debug
import List
import Set
import String exposing (String)


{-| Turn any kind of value into a string.

    toString 42                == "42"
    toString [1,2]             == "[1,2]"
    toString ('a', "cat", 13)  == "('a',\"cat\",13)"
    toString "he said, \"hi\"" == "\"he said, \\\"hi\\\"\""

Strings and characters are quoted and escaped. Records show their field
names. Dictionaries and sets show entries in key order.
-}
toString : a -> String
toString =
  Elm.Kernel.Debug.toString


{-| Write a tagged value to standard error, then return the value.

    1 + log "number" 1        -- equals 2, logs "number: 1"
    length (log "start" [])   -- equals 0, logs "start: []"

-}
log : String -> a -> a
log label value =
  always value (write label (toString value))


write : String -> String -> Bool
write =
  Elm.Kernel.Debug.log


{-| This is a placeholder for code that you will write later.

For example, if you are working with a large union type and have partially
completed a case expression, it may make sense to do this:

    type Entity = Ship | Fish | Captain | Seagull

    drawEntity entity =
      case entity of
        Ship ->
          ...

        Fish ->
          ...

        _ ->
          Debug.todo "handle Captain and Seagull"

Reaching `Debug.todo` stops the program and prints the supplied message.
Use `Maybe` or `Result` for recoverable errors.
-}
todo : String -> a
todo =
  Elm.Kernel.Debug.todo


-- The compiler specializes these for each collection type it prints.
showList : List a -> String
showList xs =
  "[" ++ String.join "," (List.map toString xs) ++ "]"


showDict : Dict.Dict k v -> String
showDict dict =
  "Dict.fromList " ++ showList (Dict.toList dict)


showSet : Set.Set a -> String
showSet set =
  "Set.fromList " ++ showList (Set.toList set)


showArray : Array.Array a -> String
showArray array =
  "Array.fromList " ++ showList (Array.toList array)
