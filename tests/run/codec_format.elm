module Main exposing (main)

import Codec exposing (Problem, Reader, Writer)
import Dict exposing (Dict)


type Data
    = Null
    | Truth Bool
    | Whole Int
    | Real Float
    | Text String
    | Items (List Data)
    | Fields (List ( String, Data ))
    | Name String


type Out
    = Out (List Data)


put : Data -> Out -> Out
put data (Out open) =
    case open of
        (Items items) :: rest ->
            Out (Items (items ++ [ data ]) :: rest)

        (Name name) :: (Fields fields) :: rest ->
            Out (Fields (fields ++ [ ( name, data ) ]) :: rest)

        _ ->
            Out (data :: open)


close : Out -> Out
close (Out open) =
    case open of
        data :: rest ->
            put data (Out rest)

        [] ->
            Out []


instance Writer Out where
    writeNull =
        put Null

    writeBool b =
        put (Truth b)

    writeInt n =
        put (Whole n)

    writeFloat x =
        put (Real x)

    writeString s =
        put (Text s)

    startList _ (Out open) =
        Out (Items [] :: open)

    nextItem _ out =
        out

    endList =
        close

    startObject _ (Out open) =
        Out (Fields [] :: open)

    nextField _ name (Out open) =
        Out (Name name :: open)

    endObject =
        close


no : Data -> Result Problem a
no data =
    Err (Codec.problem ("not this: " ++ Debug.toString data))


instance Reader Data where
    readNull data =
        data == Null

    readBool data =
        case data of
            Truth b ->
                Ok b

            _ ->
                no data

    readInt data =
        case data of
            Whole n ->
                Ok n

            _ ->
                no data

    readFloat data =
        case data of
            Real x ->
                Ok x

            _ ->
                no data

    readString data =
        case data of
            Text s ->
                Ok s

            _ ->
                no data

    foldItems f done data =
        case data of
            Items items ->
                List.foldl (\one ( i, so ) -> ( i + 1, Result.andThen (f i one) so )) ( 0, Ok done ) items |> Tuple.second

            _ ->
                no data

    foldFields f done data =
        case data of
            Fields fields ->
                List.foldl (\( name, one ) so -> Result.andThen (f name one) so) (Ok done) fields

            _ ->
                no data

    findField name data =
        case data of
            Fields fields ->
                Dict.get name (Dict.fromList fields)

            _ ->
                Nothing

    readObject data =
        case data of
            Fields _ ->
                Ok ()

            _ ->
                no data

    onlyField data =
        case data of
            Fields [ field ] ->
                Just field

            _ ->
                Nothing

    itemOf i count data =
        case data of
            Items items ->
                case List.drop i items of
                    one :: _ ->
                        if List.length items == count then
                            Ok one

                        else
                            no data

                    [] ->
                        no data

            _ ->
                no data


write : Encode a => a -> Data
write a =
    case Codec.encode a (Out []) of
        Out [ data ] ->
            data

        _ ->
            Null


read : Decode a => Data -> Result String a
read data =
    Result.mapError Codec.problemToString (Codec.decode data)


type Expr a
    = Zero
    | Leaf a
    | Add (Expr a) (Expr a)
    | Named { name : String, of_ : Maybe (Expr a) }
    deriving (Encode, Decode)


type alias Row =
    { zeta : Expr Int, alpha : Dict String (List Float), mid : ( Char, Bool, () ), keys : Dict Int String, none : {} }


row : Row
row =
    { zeta = Add (Leaf 1) (Named { name = "n", of_ = Just (Add Zero (Leaf 2)) })
    , alpha = Dict.fromList [ ( "b", [ 1.5 ] ), ( "a", [] ) ]
    , mid = ( 'é', True, () )
    , keys = Dict.fromList [ ( 2, "two" ), ( 1, "one" ) ]
    , none = {}
    }


readExpr : Data -> Result String (Expr Int)
readExpr =
    read


readRow : Data -> Result String Row
readRow =
    read


main : String
main =
    String.join "\n"
        [ Debug.toString (write row)
        , Debug.toString (readRow (write row))
        , Debug.toString (readExpr (Text "Leaf"))
        , Debug.toString (readExpr (Fields [ ( "Zero", Null ) ]))
        , Debug.toString (readExpr (Fields [ ( "Add", Items [ Text "Zero", Fields [ ( "Leaf", Real 1 ) ] ] ) ]))
        , Debug.toString (readExpr (Fields [ ( "Named", Fields [ ( "name", Text "x" ), ( "more", Null ) ] ) ]))
        , Debug.toString (readRow (Fields [ ( "alpha", Fields [ ( "a b", Items [ Real 1, Null ] ) ] ) ]))
        , Debug.toString (readRow (Items []))
        ]
