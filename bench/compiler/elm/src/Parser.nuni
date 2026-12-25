module Parser exposing (parse)

import Lexer exposing (Kind(..), Token)
import Syntax exposing (Decl, Expr(..), Op(..), Pos, error)


type alias Parser a =
    List Token -> Result String ( a, List Token )


-- The lexer leaves an End token carrying the position after the last character.
peek : List Token -> Token
peek tokens =
    case tokens of
        first :: _ ->
            first

        [] ->
            { pos = { line = 1, column = 1 }, kind = End }


expect : String -> Parser Pos
expect symbol tokens =
    let
        t = peek tokens
    in
    if t.kind == Mark symbol then
        Ok ( t.pos, List.drop 1 tokens )

    else
        Err (error t.pos ("expected " ++ symbol))


name : Parser ( Pos, String )
name tokens =
    let
        t = peek tokens
    in
    case t.kind of
        Name value ->
            Ok ( ( t.pos, value ), List.drop 1 tokens )

        _ ->
            Err (error t.pos "expected name")


after : String -> Parser a -> Parser a
after symbol next tokens =
    expect symbol tokens |> Result.andThen (\( _, rest ) -> next rest)


before : String -> Parser a -> Parser a
before symbol inner tokens =
    inner tokens
        |> Result.andThen
            (\( value, rest ) ->
                expect symbol rest |> Result.map (\( _, tail ) -> ( value, tail ))
            )


parse : List Token -> Result String (List (Decl String))
parse tokens =
    declarations tokens []


declarations : List Token -> List (Decl String) -> Result String (List (Decl String))
declarations tokens rev =
    case (peek tokens).kind of
        End ->
            Ok (List.reverse rev)

        _ ->
            case declaration tokens of
                Ok ( decl, rest ) ->
                    declarations rest (decl :: rev)

                Err message ->
                    Err message


declaration : Parser (Decl String)
declaration tokens =
    after "fun" name tokens
        |> Result.andThen
            (\( ( p, fn ), rest ) ->
                after "(" (before ")" name) rest
                    |> Result.andThen
                        (\( ( _, arg ), tail ) ->
                            after "=" (before ";" expression) tail
                                |> Result.map
                                    (\( body, more ) ->
                                        ( { name = fn, pos = p, arg = arg, body = body }, more )
                                    )
                        )
            )


expression : Parser (Expr String)
expression tokens =
    let
        first = peek tokens
    in
    case first.kind of
        Mark "let" ->
            name (List.drop 1 tokens)
                |> Result.andThen
                    (\( ( _, binder ), rest ) ->
                        after "=" expression rest
                            |> Result.andThen
                                (\( value, tail ) ->
                                    after "in" expression tail
                                        |> Result.map (\( body, more ) -> ( Let first.pos binder value body, more ))
                                )
                    )

        Mark "if" ->
            expression (List.drop 1 tokens)
                |> Result.andThen
                    (\( test, rest ) ->
                        after "then" expression rest
                            |> Result.andThen
                                (\( yes, tail ) ->
                                    after "else" expression tail
                                        |> Result.map (\( no, more ) -> ( If first.pos test yes (peek tail).pos no, more ))
                                )
                    )

        _ ->
            binary 1 tokens


-- Left and right binding powers. Cons is the only right-associative operator.
operator : Kind -> Maybe ( Op, Int, Int )
operator kind =
    case kind of
        Mark "::" -> Just ( Cons, 1, 1 )
        Mark "<" -> Just ( Less, 2, 3 )
        Mark "+" -> Just ( Add, 3, 4 )
        Mark "-" -> Just ( Sub, 3, 4 )
        Mark "++" -> Just ( Cat, 3, 4 )
        Mark "*" -> Just ( Mul, 4, 5 )
        _ -> Nothing


binary : Int -> Parser (Expr String)
binary minimum tokens =
    atom tokens |> Result.andThen (\( left, rest ) -> extend minimum left rest)


extend : Int -> Expr String -> Parser (Expr String)
extend minimum left tokens =
    let
        t = peek tokens
        rest = List.drop 1 tokens
    in
    case t.kind of
        Mark "(" ->
            before ")" expression rest
                |> Result.andThen (\( arg, tail ) -> extend minimum (Call t.pos left arg) tail)

        _ ->
            case operator t.kind of
                Just ( op, power, rightPower ) ->
                    if power < minimum then
                        Ok ( left, tokens )

                    else
                        binary rightPower rest
                            |> Result.andThen
                                (\( right, tail ) ->
                                    extend minimum (Binary t.pos op left right) tail
                                )

                Nothing ->
                    Ok ( left, tokens )


atom : Parser (Expr String)
atom tokens =
    let
        t = peek tokens
        rest = List.drop 1 tokens
    in
    case t.kind of
        Name value -> Ok ( Use t.pos value, rest )
        Numeric n -> Ok ( Number t.pos n, rest )
        Quoted s -> Ok ( Text t.pos s, rest )
        Mark "true" -> Ok ( Truth t.pos True, rest )
        Mark "false" -> Ok ( Truth t.pos False, rest )
        Mark "(" -> before ")" expression rest
        Mark "[" ->
            if (peek rest).kind == Mark "]" then
                Ok ( Items t.pos [], List.drop 1 rest )

            else
                items t.pos [] rest

        _ ->
            Err (error t.pos "expected expression")


items : Pos -> List (Expr String) -> Parser (Expr String)
items p rev tokens =
    expression tokens
        |> Result.andThen
            (\( item, rest ) ->
                if (peek rest).kind == Mark "," then
                    items p (item :: rev) (List.drop 1 rest)

                else
                    expect "]" rest
                        |> Result.map (\( _, tail ) -> ( Items p (List.reverse (item :: rev)), tail ))
            )
