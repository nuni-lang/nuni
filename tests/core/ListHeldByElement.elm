module Main exposing (main)

-- An element that holds the list it is put before. Were it put in that list's own block, the
-- block would hold itself and never be freed: the check of the heap at exit finds that.


type Node
    = Node String (List Node)


nodes : Int -> List Node -> List Node
nodes n seen =
    if n <= 0 then
        seen

    else
        nodes (n - 1) (Node (String.fromInt n) seen :: seen)


type Value
    = Num Int
    | Closure (List ( Int, Value )) Int


bind : Int -> List ( Int, Value ) -> List ( Int, Value )
bind n env =
    if n <= 0 then
        env

    else
        bind (n - 1) (( n, Closure env n ) :: env)


depth : List ( Int, Value ) -> Int
depth env =
    case env of
        ( _, Closure held k ) :: _ ->
            1 + List.length held + k

        _ ->
            7


functions : Int -> List (Int -> Int) -> List (Int -> Int)
functions n fs =
    if n <= 0 then
        fs

    else
        functions (n - 1) ((\x -> x + n + List.length fs) :: fs)


rounds : Int -> ( Int, Int, Int ) -> ( Int, Int, Int )
rounds n ( a, b, c ) =
    if n <= 0 then
        ( a, b, c )

    else
        rounds (n - 1)
            ( a + List.length (nodes (modBy 9 n) [])
            , b + depth (bind (3 + modBy 2 n) [ ( 0, Num n ) ])
            , List.foldl (\f x -> f x) c (functions 3 [ \x -> x + n ])
            )


main : String
main =
    Debug.toString (rounds 40 ( 0, 0, 0 ))
