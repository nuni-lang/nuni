module Lexer exposing (Kind(..), Token, lex)

import Syntax exposing (Pos, error)


type Kind
    = Name String
    | Numeric Int
    | Quoted String
    | Mark String
    | End


type alias Token =
    { pos : Pos, kind : Kind }


lex : String -> Result String (List Token)
lex source =
    scan { line = 1, column = 1 } (String.toList source) []


advance : Pos -> Int -> Pos
advance p n =
    { p | column = p.column + n }


scan : Pos -> List Char -> List Token -> Result String (List Token)
scan p chars tokens =
    let
        emit kind width rest =
            scan (advance p width) rest ({ pos = p, kind = kind } :: tokens)
    in
    case chars of
        [] ->
            Ok (List.reverse ({ pos = p, kind = End } :: tokens))

        '\n' :: rest ->
            scan { line = p.line + 1, column = 1 } rest tokens

        '#' :: rest ->
            comment (advance p 1) rest tokens

        '"' :: rest ->
            quoted p rest [] tokens

        '+' :: '+' :: rest ->
            emit (Mark "++") 2 rest

        ':' :: ':' :: rest ->
            emit (Mark "::") 2 rest

        c :: rest ->
            if c == ' ' || c == '\t' || c == '\u{000D}' then
                scan (advance p 1) rest tokens

            else if Char.isDigit c then
                digits p chars 0 0 tokens

            else if Char.isAlpha c || c == '_' then
                word p rest [ c ] tokens

            else if List.member c [ '(', ')', '[', ']', ',', ';', '=', '<', '+', '-', '*' ] then
                emit (Mark (String.fromChar c)) 1 rest

            else
                Err (error p "unexpected character")


comment : Pos -> List Char -> List Token -> Result String (List Token)
comment p chars tokens =
    case chars of
        '\n' :: _ ->
            scan p chars tokens

        _ :: rest ->
            comment (advance p 1) rest tokens

        [] ->
            scan p [] tokens


word : Pos -> List Char -> List Char -> List Token -> Result String (List Token)
word p chars rev tokens =
    case chars of
        c :: rest ->
            if Char.isAlphaNum c || c == '_' then
                word p rest (c :: rev) tokens

            else
                finishWord p chars rev tokens

        [] ->
            finishWord p [] rev tokens


finishWord : Pos -> List Char -> List Char -> List Token -> Result String (List Token)
finishWord p chars rev tokens =
    let
        name = String.fromList (List.reverse rev)
        kind =
            if List.member name [ "fun", "if", "then", "else", "let", "in", "true", "false" ] then
                Mark name
            else
                Name name
    in
    scan (advance p (String.length name)) chars ({ pos = p, kind = kind } :: tokens)


digits : Pos -> List Char -> Int -> Int -> List Token -> Result String (List Token)
digits p chars n width tokens =
    case chars of
        c :: rest ->
            if Char.isDigit c then
                let
                    value = n * 10 + Char.toCode c - Char.toCode '0'
                in
                if value > 2147483647 then
                    Err (error p "integer too large")

                else
                    digits p rest value (width + 1) tokens

            else
                scan (advance p width) chars ({ pos = p, kind = Numeric n } :: tokens)

        [] ->
            scan (advance p width) [] ({ pos = p, kind = Numeric n } :: tokens)


quoted : Pos -> List Char -> List Char -> List Token -> Result String (List Token)
quoted p chars rev tokens =
    case chars of
        '"' :: rest ->
            let
                value = String.fromList (List.reverse rev)
            in
            scan (advance p (String.length value + 2)) rest ({ pos = p, kind = Quoted value } :: tokens)

        '\\' :: _ ->
            Err (error (advance p (1 + List.length rev)) "unsupported escape")

        c :: rest ->
            if c == '\n' || c == '\u{000D}' then
                Err (error p "unterminated string")

            else
                quoted p rest (c :: rev) tokens

        [] ->
            Err (error p "unterminated string")
