-- elmx-test: patterns.case
-- expect: accept
-- expect-type: f : elm/core:Maybe.Maybe (elm/core:Maybe.Maybe elm/core:Basics.Bool) -> number0
-- expect-type: g : (elm/core:Basics.Bool, elm/core:Basics.Bool) -> number0
-- expect-resolved: f = ;
-- expect-resolved: g = ;
module Main exposing (..)


f m =
    case m of
        Just (Just True) ->
            1

        Just (Just False) ->
            2

        Just Nothing ->
            3

        Nothing ->
            4


g p =
    case p of
        ( True, _ ) ->
            1

        ( _, True ) ->
            2

        ( False, False ) ->
            3
