-- nuni-test: types.infinite
-- expect: reject types
-- regress: M4-CP8-R1-F1
-- expect-region: 21:17-21:19
module Main exposing (..)

-- `elem :: after` with `elem : List a` and `after : List a` needs `a = List a`: the cycle
-- closes through two lists linked before their elements are compared, with no variable
-- bound to a type containing it (an I9 mutant of guid75/ziplist; CP8 review).


type ZipList a
    = Empty
    | Zipper (List a) a (List a)


backward : ZipList a -> ZipList a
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
