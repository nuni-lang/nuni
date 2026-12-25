module Peg.Parse exposing (..)

import Dict exposing (Dict)
import Peg.Rule exposing (Rule(..))


type ErrorCode
    = Critical
    | NotMatch


{-| parseRule parses a single rule in a PEG grammar.
-}
parseRule parserState rule =
    case rule of
        Sequence sequence ->
            parseSequence parserState sequence

        Choice choice ->
            parseOrderedChoice parserState choice

        ZeroOrMore repeatRule ->
            parseZeroOrMore parserState repeatRule

        OneOrMore repeatRule ->
            parseOneOrMore parserState repeatRule

        Optional optionalRule ->
            parseOptional parserState optionalRule

        PositiveLookahead andRule ->
            parseAndPredicate parserState andRule

        ConditionalPredicate expr ->
            let
                ( success, newState ) =
                    parsePredicate parserState expr
            in
            if success then
                Ok newState

            else
                Err
                    { position = parserState.position
                    , message = "ConditionalPredicate not fully implemented"
                    , code = NotMatch
                    }

        NegativeLookahead notRule ->
            parseNotPredicate parserState notRule

        Collect collect ->
            parseCollect parserState collect

        Action action ->
            parseAction parserState action

        MatchLiteral string ->
            parseMatchLiteral parserState string

        MatchAny ->
            parseMatchAny parserState

        MatchNot character ->
            parseMatchNot parserState character

        RuleRef ref ->
            parseRuleRef parserState ref


{-| parseSequence parses a sequence of rules in a PEG grammar.
-}
parseSequence parserState rules =
    case rules of
        [] ->
            Ok parserState

        rule :: remainingRules ->
            case parseRule parserState rule of
                Ok updatedState ->
                    parseSequence updatedState remainingRules

                Err error ->
                    Err error


{-| parseOrderedChoice parses a choice of rules in a PEG grammar.
-}
parseOrderedChoice parserState rules =
    case rules of
        [] ->
            Err
                { position = parserState.position
                , message = "No rules matched"
                , code = NotMatch
                }

        rule :: remainingRules ->
            case parseRule parserState rule of
                Ok updatedState ->
                    Ok updatedState

                Err error ->
                    if error.code == Critical then
                        Err error

                    else
                        parseOrderedChoice parserState remainingRules


{-| parseZeroOrMore parses zero or more repetitions of a rule in a PEG grammar.
-}
parseZeroOrMore parserState rule =
    let
        parseMore updatedState =
            case parseRule updatedState rule of
                Ok nextState ->
                    parseMore nextState

                Err err ->
                    if err.code == Critical then
                        Err err

                    else
                        Ok updatedState
    in
    parseMore parserState


{-| parseOneOrMore parses one or more repetitions of a rule in a PEG grammar.
-}
parseOneOrMore parserState rule =
    case parseRule parserState rule of
        Ok updatedState ->
            parseZeroOrMore updatedState rule

        Err error ->
            Err error


{-| parseOptional parses an optional rule in a PEG grammar.
-}
parseOptional parserState rule =
    case parseRule parserState rule of
        Ok updatedState ->
            Ok updatedState

        Err _ ->
            Ok parserState


{-| parseAndPredicate parses a predicate in a PEG grammar that must be matched for the overall match to succeed but not consumed from the input and remains available for subsequent matching.
-}
parseAndPredicate parserState rule =
    case parseRule parserState rule of
        Ok updatedState ->
            Ok updatedState

        Err error ->
            Err error


{-| parseNotPredicate parses a predicate in a PEG grammar that must not be matched for the overall match to succeed.
-}
parseNotPredicate parserState rule =
    case parseRule parserState rule of
        Ok _ ->
            Err
                { position = parserState.position
                , message = "Unexpected match when parseNotPredicate"
                , code = NotMatch
                }

        Err err ->
            if err.code == Critical then
                Err err

            else
                Ok parserState


{-| parsePredicate parses a conditional predicate in a PEG grammar,
-}
parsePredicate parserState name =
    parserState.predicates name parserState.accumulate parserState.state
        |> Tuple.mapSecond (\state -> { parserState | state = state })


{-| parseAction parses an action in a PEG grammar that should be performed when the rule is matched.
-}
parseAction parserState action =
    case parserState.actions action parserState.accumulate parserState.state of
        Ok state ->
            Ok { parserState | state = state }

        Err err ->
            Err
                { position = .position parserState
                , message = "Fail Action(" ++ action ++ "): " ++ err
                , code = Critical
                }


parseCollect parserState rule =
    let
        preRuleAccumulateState =
            { parserState
                | collect = True
                , accumulate = ""
            }
    in
    parseRule preRuleAccumulateState rule
        |> Result.map
            (\stateAfterRule -> { stateAfterRule | collect = False })


parseMatchAny parserState =
    let
        { input, position, collect, accumulate } =
            parserState

        char =
            String.slice position (position + 1) input
    in
    if String.length char == 1 then
        let
            updatedParserState =
                { parserState | position = position + 1 }
        in
        if collect then
            Ok { updatedParserState | accumulate = accumulate ++ char }

        else
            Ok updatedParserState

    else
        Err
            { position = position
            , message = "parseMatchAny: Unexpected end of input"
            , code = NotMatch
            }


parseMatchNot parserState character =
    let
        { input, position, collect, accumulate } =
            parserState

        char =
            String.slice position (position + 1) input
                |> String.toList
                |> List.head
                |> Maybe.withDefault ' '
    in
    if char /= character then
        let
            updatedParserState =
                { parserState | position = position + 1 }
        in
        if collect then
            Ok { updatedParserState | accumulate = accumulate ++ String.fromChar char }

        else
            Ok updatedParserState

    else
        Err
            { position = position
            , message = "parseMatchNot: Unexpected end of input"
            , code = NotMatch
            }


{-| parseMatch parses a rule in a PEG grammar that matches a specific string.
-}
parseMatchLiteral parserState string =
    let
        { input, position, collect, accumulate } =
            parserState
    in
    if String.startsWith string (String.dropLeft position input) then
        let
            updatedParserState =
                { parserState | position = position + String.length string }
        in
        if collect then
            Ok { updatedParserState | accumulate = updatedParserState.accumulate ++ string }

        else
            Ok updatedParserState

    else
        Err
            { position = position
            , message = "parseMatchLiteral: Match failed"
            , code = NotMatch
            }


{-| parseRuleRef parses a reference to another rule in a PEG grammar.
-}
parseRuleRef parserState ref =
    case Dict.get ref (.grammar parserState) of
        Just rule ->
            parseRule parserState rule

        Nothing ->
            Err
                { position = .position parserState
                , message = "Rule \"" ++ ref ++ "\" not found"
                , code = Critical
                }
