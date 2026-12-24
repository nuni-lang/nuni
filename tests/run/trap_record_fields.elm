-- elmx-test: eval.record
module Main exposing (main)

-- A record's fields are evaluated in source order, not in the order of their names: `zeta`
-- traps first.


main : String
main =
    let
        r =
            { zeta = Debug.todo "zeta", alpha = Debug.todo "alpha" }
    in
    r.alpha ++ r.zeta
