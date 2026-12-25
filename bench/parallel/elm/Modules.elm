module Modules exposing (byModule, byPhase, run)

import Console
import Dict exposing (Dict)
import Emit
import Infer exposing (Scheme, Type(..))
import Lexer
import Optimize
import Parser
import Resolve
import Set
import Syntax exposing (Decl, Ref)
import Task exposing (Task)


type alias Interfaces =
    Dict String Scheme


type alias File a =
    { imports : List String, body : a }


interfaces : Int -> Interfaces
interfaces count =
    let
        exports i =
            let
                suffix = String.fromInt i

                a = Var 0
            in
            [ ( "id" ++ suffix, Scheme [ 0 ] (Arrow a a) )
            , ( "wrap" ++ suffix, Scheme [ 0 ] (Arrow a (Sequence a)) )
            ]
    in
    List.range 0 (count - 1) |> List.concatMap exports |> Dict.fromList


expect : Result String a -> a
expect result =
    case result of
        Ok value -> value

        Err message -> Debug.todo message


lex : String -> File (List Lexer.Token)
lex input =
    case String.split "\t" input of
        [ names, source ] ->
            File (String.words names) (expect (Lexer.lex source))

        _ ->
            Debug.todo "missing imports"


parse : File (List Lexer.Token) -> File (List (Decl String))
parse file =
    File file.imports (expect (Parser.parse file.body))


resolve : Interfaces -> File (List (Decl String)) -> ( Interfaces, List (Decl Ref) )
resolve shared file =
    let
        lookup name =
            case Dict.get name shared of
                Just scheme -> ( name, scheme )

                Nothing -> Debug.todo name

        imports =
            Dict.fromList (List.map lookup file.imports)
    in
    ( imports, expect (Resolve.resolveWith (Set.fromList file.imports) file.body) )


check : ( Interfaces, List (Decl Ref) ) -> List (Decl Ref)
check ( imports, tree ) =
    expect (Infer.checkWith imports tree)


byModule : Interfaces -> List String -> List String
byModule shared =
    List.parallelMap (lex >> parse >> resolve shared >> check >> Optimize.fold >> Emit.bytecode)


byPhase : Interfaces -> List String -> List String
byPhase shared files =
    files
        |> List.parallelMap lex
        |> List.parallelMap parse
        |> List.parallelMap (resolve shared)
        |> List.parallelMap check
        |> List.parallelMap Optimize.fold
        |> List.parallelMap Emit.bytecode


run : (Interfaces -> List String -> List String) -> Task String ()
run compile =
    Console.readAll
        |> Task.andThen
            (\input ->
                let
                    files = String.split "\n\n" input
                in
                compile (interfaces 4096) files |> String.concat |> Console.write
            )
