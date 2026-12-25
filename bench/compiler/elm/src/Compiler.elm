module Compiler exposing (compile)

import Emit
import Infer
import Lexer
import Optimize
import Parser
import Resolve


compile : String -> Result String String
compile source =
    Lexer.lex source
        |> Result.andThen Parser.parse
        |> Result.andThen Resolve.resolve
        |> Result.andThen Infer.check
        |> Result.map Optimize.fold
        |> Result.map Emit.bytecode
