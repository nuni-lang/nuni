module Main exposing (main)

-- Values that refer to themselves in a function: alone, in a group, of any type.


type Stream a
    = Stream a (() -> Stream a)


ones : Stream Int
ones =
    Stream 1 (\_ -> ones)


ping : Stream String
ping =
    Stream "ping" (\_ -> pong)


pong : Stream String
pong =
    Stream "pong" (\_ -> pang 0)


pang : Int -> Stream String
pang n =
    if n > 1 then
        ping

    else
        Stream ("pang" ++ String.fromInt n) (\_ -> pang (n + 1))


nothings : Stream (Maybe a)
nothings =
    Stream Nothing (\_ -> nothings)


take : Int -> Stream a -> List a
take n (Stream a next) =
    if n <= 0 then
        []

    else
        a :: take (n - 1) (next ())


type Parser a
    = Parser (List Char -> Maybe ( a, List Char ))


run : Parser a -> List Char -> Maybe ( a, List Char )
run (Parser p) =
    p


char : Char -> Parser Char
char c =
    Parser
        (\s ->
            case s of
                d :: rest ->
                    if c == d then
                        Just ( c, rest )

                    else
                        Nothing

                [] ->
                    Nothing
        )


andThen : (a -> Parser b) -> Parser a -> Parser b
andThen f p =
    Parser (\s -> run p s |> Maybe.andThen (\( a, rest ) -> run (f a) rest))


or : Parser a -> Parser a -> Parser a
or a b =
    Parser
        (\s ->
            case run a s of
                Nothing ->
                    run b s

                found ->
                    found
        )


succeed : a -> Parser a
succeed a =
    Parser (\s -> Just ( a, s ))


{-| The depth of brackets in brackets. -}
nest : Parser Int
nest =
    or
        (char '(' |> andThen (\_ -> nest) |> andThen (\n -> char ')' |> andThen (\_ -> succeed (n + 1))))
        (succeed 0)


table : { size : Int, next : () -> Int }
table =
    { size = 3, next = \_ -> table.size + 1 }


evens : Stream Int
evens =
    Stream 0 (\_ -> odds)


odds : Stream Int
odds =
    Stream 1 (\_ -> evens)


chars : List ( Char, () -> Int )
chars =
    [ 'a', 'b' ] |> List.map (\c -> ( c, \_ -> List.length chars ))


main : String
main =
    String.join "\n"
        [ Debug.toString (take 4 ones)
        , Debug.toString (take 7 ping)
        , Debug.toString ( take 2 nothings == [ Nothing, Just 1 ], take 1 nothings == [ Just "" ] )
        , Debug.toString (take 5 odds)
        , Debug.toString (run nest (String.toList "((()))x"))
        , Debug.toString (table.next ())
        , Debug.toString (List.map (\( c, count ) -> ( c, count () )) chars)
        , Debug.toString (List.sum (take 100000 ones))
        ]
