module Syntax exposing (Decl, Expr(..), Op(..), Pos, Ref(..), error, position)


type alias Pos =
    { line : Int, column : Int }


error : Pos -> String -> String
error p message =
    String.fromInt p.line ++ ":" ++ String.fromInt p.column ++ ": " ++ message


type alias Decl a =
    { name : String, pos : Pos, arg : String, body : Expr a }


-- The parser produces Expr String. Resolution replaces every use with a Ref.
type Expr a
    = Number Pos Int
    | Text Pos String
    | Truth Pos Bool
    | Use Pos a
    | Items Pos (List (Expr a))
    | Call Pos (Expr a) (Expr a)
    | Binary Pos Op (Expr a) (Expr a)
    | Let Pos String (Expr a) (Expr a)
    | If Pos (Expr a) (Expr a) Pos (Expr a)


type Ref
    = Global String
    | Local Int


type Op
    = Add
    | Sub
    | Mul
    | Less
    | Cat
    | Cons


position : Expr a -> Pos
position expr =
    case expr of
        Number p _ -> p
        Text p _ -> p
        Truth p _ -> p
        Use p _ -> p
        Items p _ -> p
        Call p _ _ -> p
        Binary p _ _ _ -> p
        Let p _ _ _ -> p
        If p _ _ _ _ -> p
