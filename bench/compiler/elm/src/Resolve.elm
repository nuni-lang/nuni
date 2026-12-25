module Resolve exposing (resolve, resolveWith)

import Set exposing (Set)
import Syntax exposing (Decl, Expr(..), Ref(..), error)


resolve : List (Decl String) -> Result String (List (Decl Ref))
resolve decls =
    resolveWith Set.empty decls


resolveWith : Set String -> List (Decl String) -> Result String (List (Decl Ref))
resolveWith imports decls =
    definitions imports [] decls


definitions : Set String -> List (Decl Ref) -> List (Decl String) -> Result String (List (Decl Ref))
definitions globals rev decls =
    case decls of
        [] ->
            Ok (List.reverse rev)

        fn :: rest ->
            if Set.member fn.name globals then
                Err (error fn.pos ("duplicate function " ++ fn.name))

            else
                let
                    visible = Set.insert fn.name globals
                in
                case walk visible [ fn.arg ] fn.body of
                    Err message ->
                        Err message

                    Ok body ->
                        definitions visible
                            ({ name = fn.name, pos = fn.pos, arg = fn.arg, body = body } :: rev)
                            rest


depth : String -> Int -> List String -> Maybe Int
depth name index locals =
    case locals of
        [] ->
            Nothing

        x :: xs ->
            if x == name then
                Just index

            else
                depth name (index + 1) xs


walk : Set String -> List String -> Expr String -> Result String (Expr Ref)
walk globals locals expr =
    let
        visit = walk globals locals
    in
    case expr of
        Number p n -> Ok (Number p n)
        Text p s -> Ok (Text p s)
        Truth p b -> Ok (Truth p b)

        Use p name ->
            case depth name 0 locals of
                Just i ->
                    Ok (Use p (Local i))

                Nothing ->
                    if Set.member name globals then
                        Ok (Use p (Global name))

                    else
                        Err (error p ("unknown name " ++ name))

        Items p xs ->
            walkItems globals locals [] xs |> Result.map (Items p)

        Binary p op a b ->
            Result.map2 (Binary p op) (visit a) (visit b)

        Call p fn arg ->
            Result.map2 (Call p) (visit fn) (visit arg)

        Let p name value body ->
            Result.map2 (Let p name) (visit value) (walk globals (name :: locals) body)

        If p test yes branch no ->
            Result.map3 (\a b c -> If p a b branch c) (visit test) (visit yes) (visit no)


walkItems : Set String -> List String -> List (Expr Ref) -> List (Expr String) -> Result String (List (Expr Ref))
walkItems globals locals rev xs =
    case xs of
        [] ->
            Ok (List.reverse rev)

        x :: rest ->
            case walk globals locals x of
                Err message ->
                    Err message

                Ok item ->
                    walkItems globals locals (item :: rev) rest
