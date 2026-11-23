-- nuni-test: grammar.type.unit, grammar.decl.type
-- expect: accept
module Main exposing (..)


type alias R a =
    { a | name : String, f : Int -> ( Int, () ) }


type alias E =
    {}


f : R { age : Int } -> Maybe (List a) -> ()
f r m =
    ()
