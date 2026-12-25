-- nuni-test: grammar.type.unit, grammar.decl.type
-- expect: accept
-- expect-type: f : { age : elm/core:Basics.Int, f : elm/core:Basics.Int -> (elm/core:Basics.Int, ()), name : elm/core:String.String } -> elm/core:Maybe.Maybe (elm/core:List.List t0) -> ()
-- expect-resolved: f = ;
module Main exposing (..)


type alias R a =
    { a | name : String, f : Int -> ( Int, () ) }


type alias E =
    {}


f : R { age : Int } -> Maybe (List a) -> ()
f r m =
    ()
