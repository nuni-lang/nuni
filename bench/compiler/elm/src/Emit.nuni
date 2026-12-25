module Emit exposing (bytecode)

import Syntax exposing (Decl, Expr(..), Op(..), Ref(..))


bytecode : List (Decl Ref) -> String
bytecode program =
    List.map function program |> String.concat


function : Decl Ref -> String
function fn =
    String.concat (("fn " ++ fn.name ++ "\n") :: emit fn.body [ "end\n" ])


-- Prepend each subtree's instructions to the code that follows it.
emit : Expr Ref -> List String -> List String
emit expr tail =
    case expr of
        Number _ n ->
            ("int " ++ String.fromInt n ++ "\n") :: tail

        Text _ s ->
            ("str \"" ++ s ++ "\"\n") :: tail

        Truth _ value ->
            (if value then "true\n" else "false\n") :: tail

        Use _ (Global name) ->
            ("global " ++ name ++ "\n") :: tail

        Use _ (Local index) ->
            ("load " ++ String.fromInt index ++ "\n") :: tail

        Items _ xs ->
            List.foldr emit (("list " ++ String.fromInt (List.length xs) ++ "\n") :: tail) xs

        Call _ fn arg ->
            emit fn (emit arg ("call\n" :: tail))

        Binary _ op left right ->
            emit left (emit right (instruction op :: tail))

        Let _ _ value body ->
            emit value ("bind\n" :: emit body ("unbind\n" :: tail))

        If _ test yes _ no ->
            let
                otherwise = emit no ("fi\n" :: tail)
                thenCode = emit yes ("else\n" :: otherwise)
            in
            emit test ("if\n" :: thenCode)


instruction : Op -> String
instruction op =
    case op of
        Add -> "add\n"
        Sub -> "sub\n"
        Mul -> "mul\n"
        Less -> "lt\n"
        Cat -> "cat\n"
        Cons -> "cons\n"
