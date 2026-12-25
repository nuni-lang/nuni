module Infer exposing (Scheme, Type(..), check, checkWith)

import Dict exposing (Dict)
import Set exposing (Set)
import Syntax exposing (Decl, Expr(..), Op(..), Pos, Ref(..), error, position)


type Type
    = Integer
    | Boolean
    | Str
    | Sequence Type
    | Arrow Type Type
    | Var Int


type alias Scheme =
    { quantified : List Int, body : Type }


type alias Context =
    { globals : Dict String Scheme
    , name : String
    , self : Type
    , locals : List Scheme
    }


type alias State =
    { next : Int, subst : Dict Int Type }


type alias Inferred =
    Result String ( Type, State )


check : List (Decl Ref) -> Result String (List (Decl Ref))
check decls =
    checkWith Dict.empty decls


checkWith : Dict String Scheme -> List (Decl Ref) -> Result String (List (Decl Ref))
checkWith imports decls =
    checkAll imports decls |> Result.map (\_ -> decls)


-- Completed global schemes are closed. Each function can use its own
-- variable supply and discard the substitution before checking the next.
checkAll : Dict String Scheme -> List (Decl Ref) -> Result String ()
checkAll globals decls =
    case decls of
        [] ->
            Ok ()

        fn :: rest ->
            let
                self = Arrow (Var 0) (Var 1)
                context = Context globals fn.name self [ Scheme [] (Var 0) ]
                result =
                    infer context fn.body (State 2 Dict.empty)
                        |> Result.andThen (\( body, st ) -> unify fn.pos body (Var 1) st)
            in
            case result of
                Err message ->
                    Err message

                Ok st ->
                    let
                        signature = normalize st self
                        scheme = Scheme (Set.toList (free signature)) signature
                    in
                    checkAll (Dict.insert fn.name scheme globals) rest


free : Type -> Set Int
free ty =
    case ty of
        Var i -> Set.singleton i
        Arrow a b -> Set.union (free a) (free b)
        Sequence a -> free a
        _ -> Set.empty


-- A local scheme can only retain variables from the argument or the
-- recursive function itself. Both occur in the current self type.
generalize : Context -> State -> Type -> Scheme
generalize ctx st ty =
    let
        value = normalize st ty
        outer = free (normalize st ctx.self)
    in
    Scheme (Set.toList (Set.diff (free value) outer)) value


instantiate : Scheme -> State -> ( Type, State )
instantiate scheme st =
    case scheme.quantified of
        [] ->
            ( scheme.body, st )

        vars ->
            let
                fresh = Dict.fromList (List.indexedMap (\i v -> ( v, Var (st.next + i) )) vars)
                replace ty =
                    case ty of
                        Var i -> Maybe.withDefault ty (Dict.get i fresh)
                        Arrow a b -> Arrow (replace a) (replace b)
                        Sequence a -> Sequence (replace a)
                        _ -> ty
            in
            ( replace scheme.body, { st | next = st.next + List.length vars } )


prune : State -> Type -> Type
prune st ty =
    case ty of
        Var i ->
            case Dict.get i st.subst of
                Just t -> prune st t
                Nothing -> ty

        _ ->
            ty


normalize : State -> Type -> Type
normalize st ty =
    case prune st ty of
        Arrow a b -> Arrow (normalize st a) (normalize st b)
        Sequence a -> Sequence (normalize st a)
        t -> t


occurs : State -> Int -> Type -> Bool
occurs st id ty =
    case prune st ty of
        Var i -> id == i
        Arrow a b -> occurs st id a || occurs st id b
        Sequence a -> occurs st id a
        _ -> False


bind : Pos -> Int -> Type -> State -> Result String State
bind p id ty st =
    if occurs st id ty then
        Err (error p "infinite type")

    else
        Ok { st | subst = Dict.insert id ty st.subst }


unify : Pos -> Type -> Type -> State -> Result String State
unify p a b st =
    case ( prune st a, prune st b ) of
        ( Var i, Var j ) ->
            if i == j then Ok st else bind p i (Var j) st

        ( Var i, t ) -> bind p i t st
        ( t, Var i ) -> bind p i t st
        ( Integer, Integer ) -> Ok st
        ( Boolean, Boolean ) -> Ok st
        ( Str, Str ) -> Ok st
        ( Sequence x, Sequence y ) -> unify p x y st
        ( Arrow x y, Arrow u v ) ->
            unify p x u st |> Result.andThen (unify p y v)

        _ ->
            Err (error p "type mismatch")


lookup : Context -> Ref -> Maybe Scheme
lookup ctx ref =
    case ref of
        Local index ->
            List.get index ctx.locals

        Global name ->
            if name == ctx.name then
                Just (Scheme [] ctx.self)

            else
                Dict.get name ctx.globals


infer : Context -> Expr Ref -> State -> Inferred
infer ctx expr st =
    case expr of
        Number _ _ -> Ok ( Integer, st )
        Truth _ _ -> Ok ( Boolean, st )
        Text _ _ -> Ok ( Str, st )

        Use p ref ->
            case lookup ctx ref of
                Just scheme -> Ok (instantiate scheme st)
                Nothing -> Err (error p "unresolved reference")

        Items _ xs ->
            elements ctx (Var st.next) xs { st | next = st.next + 1 }

        Let _ _ value body ->
            infer ctx value st
                |> Result.andThen
                    (\( ty, next ) ->
                        infer { ctx | locals = generalize ctx next ty :: ctx.locals } body next
                    )

        If p test yes branch no ->
            infer ctx test st
                |> Result.andThen (\( ty, s ) -> unify p ty Boolean s)
                |> Result.andThen (infer ctx yes)
                |> Result.andThen
                    (\( a, s ) ->
                        infer ctx no s
                            |> Result.andThen (\( b, t ) -> unify branch a b t)
                            |> Result.map (\t -> ( a, t ))
                    )

        Call p fn arg ->
            pair ctx fn arg st
                |> Result.andThen
                    (\( f, a, s ) ->
                        let
                            result = Var s.next
                        in
                        unify p f (Arrow a result) { s | next = s.next + 1 }
                            |> Result.map (\t -> ( result, t ))
                    )

        Binary p op left right ->
            pair ctx left right st
                |> Result.andThen (\( a, b, s ) -> binary p op a b s)


pair : Context -> Expr Ref -> Expr Ref -> State -> Result String ( Type, Type, State )
pair ctx left right st =
    infer ctx left st
        |> Result.andThen
            (\( a, s ) ->
                infer ctx right s |> Result.map (\( b, t ) -> ( a, b, t ))
            )


elements : Context -> Type -> List (Expr Ref) -> State -> Inferred
elements ctx item xs st =
    case xs of
        [] ->
            Ok ( Sequence item, st )

        x :: rest ->
            infer ctx x st
                |> Result.andThen (\( ty, s ) -> unify (position x) item ty s)
                |> Result.andThen (elements ctx item rest)


binary : Pos -> Op -> Type -> Type -> State -> Inferred
binary p op a b st =
    let
        both operand result =
            unify p a operand st
                |> Result.andThen (unify p b operand)
                |> Result.map (\s -> ( result, s ))
    in
    case op of
        Cons -> unify p b (Sequence a) st |> Result.map (\s -> ( Sequence a, s ))
        Cat -> both Str Str
        Less -> both Integer Boolean
        _ -> both Integer Integer
