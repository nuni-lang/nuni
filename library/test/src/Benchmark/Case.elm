module Benchmark.Case exposing (Benchmark(..))

{-| What a benchmark is, for `Benchmark` and `Benchmark.Runner`.
-}


type Benchmark
    = Case String (() -> Int)
    | Group String (List Benchmark)
