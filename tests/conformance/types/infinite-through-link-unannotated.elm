-- elmx-test: types.infinite
-- expect: reject types
-- regress: M4-CP8-R1-F1
module Main exposing (..)

-- `elem :: after` with `elem : List a` and `after : List a` needs `a = List a`: the cycle
-- closes through two lists linked before their elements are compared, with no variable
-- bound to a type containing it (an I9 mutant of guid75/ziplist; CP8 review). Unannotated, so
-- `a` is no annotation's variable and the cycle is the occurs check's (since M5 CP6, the
-- annotated version meets the annotation first).


type ZipList a
    = Empty
    | Zipper (List a) a (List a)


backward zipList =
    case zipList of
        Empty ->
            zipList

        Zipper elem before after ->
            case before of
                [] ->
                    zipList

                head :: queue ->
                    Zipper queue head (elem :: after)
