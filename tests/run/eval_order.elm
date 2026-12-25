module Main exposing (main)

-- Elm evaluates top-level values depth first from `main`, each global's dependencies in
-- the order of their names: `alpha` before `zeta`, whatever the order they are used in.


zeta : String
zeta =
    Debug.todo "zeta"


alpha : String
alpha =
    Debug.todo "alpha"


main : String
main =
    zeta ++ alpha
