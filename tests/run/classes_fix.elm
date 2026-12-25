-- elmx-test: eval.class
module Main exposing (main)


class Container f where
    change : (a -> b) -> f a -> f b


instance Container List where
    change =
        List.map


instance Container Maybe where
    change =
        Maybe.map


type Expr r
    = Num Int
    | Add r r
    | Mul r r


instance Container Expr where
    change f e =
        case e of
            Num n ->
                Num n

            Add a b ->
                Add (f a) (f b)

            Mul a b ->
                Mul (f a) (f b)


type Fix f
    = Fix (f (Fix f))


fold : Container f => (f a -> a) -> Fix f -> a
fold step (Fix inside) =
    step (change (fold step) inside)


type alias Both f a =
    { one : f a, two : f (f a) }


type Wrap f
    = Wrap (Both f Int)


bump : Container f => Wrap f -> Wrap f
bump (Wrap both) =
    Wrap { both | one = change (\n -> n + 1) both.one, two = change (change (\n -> n * 2)) both.two }


num n =
    Fix (Num n)


sum : Expr (Fix Expr)
sum =
    Add (num 3) (Fix (Mul (num 4) (num 5)))


value : Expr Int -> Int
value e =
    case e of
        Num n ->
            n

        Add a b ->
            a + b

        Mul a b ->
            a * b


depth : List Int -> Int
depth ds =
    1 + List.foldl max 0 ds


main : String
main =
    String.join " "
        [ String.fromInt (fold value (Fix sum))
        , String.fromInt (fold depth (Fix [ Fix [], Fix [ Fix [ Fix [] ] ] ]))
        , Debug.toString (bump (Wrap { one = [ 1, 2 ], two = [ [ 3 ], [], [ 4, 5 ] ] }))
        , Debug.toString (bump (Wrap { one = Just 1, two = Just Nothing }))
        ]
