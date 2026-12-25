module Optimize exposing (fold)

import Syntax exposing (Decl, Expr(..), Op(..), Pos, Ref)


fold : List (Decl Ref) -> List (Decl Ref)
fold program =
    List.map (\fn -> { fn | body = simplify fn.body }) program


simplify : Expr Ref -> Expr Ref
simplify expr =
    case expr of
        Binary p op left right ->
            constant p op (simplify left) (simplify right)

        If p test yes branch no ->
            let
                condition = simplify test
                whenTrue = simplify yes
                whenFalse = simplify no
            in
            case condition of
                Truth _ True -> whenTrue
                Truth _ False -> whenFalse
                _ -> If p condition whenTrue branch whenFalse

        Items p xs ->
            Items p (List.map simplify xs)

        Call p fn arg ->
            Call p (simplify fn) (simplify arg)

        Let p name value body ->
            Let p name (simplify value) (simplify body)

        _ ->
            expr


constant : Pos -> Op -> Expr Ref -> Expr Ref -> Expr Ref
constant p op left right =
    case ( op, left, right ) of
        ( Add, Number _ a, Number _ b ) -> Number p (a + b)
        ( Sub, Number _ a, Number _ b ) -> Number p (a - b)
        ( Mul, Number _ a, Number _ b ) -> Number p (a * b)
        ( Less, Number _ a, Number _ b ) -> Truth p (a < b)
        ( Cat, Text _ a, Text _ b ) -> Text p (a ++ b)
        _ -> Binary p op left right
