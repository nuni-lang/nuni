module Peg.PegInPeg exposing (..)

import Peg.Parse
{-| peg program for peg it self

     Grammar         <- Spacing Definition+ EndOfFile
     Definition      <- Identifier {RuleName} LEFTARROW Expression {AddGrammar}
     Expression      <- {ChoiceStart} Sequence {AddRule} (SLASH Sequence {AddRule})* {ChoiceEnd}
     Sequence        <- {SequenceStart} (Prefix {AddRule})* {SequenceEnd}
     Prefix          <- AND Action {SetConditionalPredicate}
                     / {PositiveLookaheadStart} AND Suffix {AddRule} {PositiveLookaheadEnd}
                     / {NegativeLookaheadStart} NOT Suffix {AddRule} {NegativeLookaheadEnd}
                     / Suffix
     Suffix          <- Primary ( QUERY {SetOptional} / STAR {SetZeroOrMore} / PLUS {SetOneOrMore} )?
     Primary         <- Identifier !LEFTARROW {SetRuleRef}
                     / OPEN Expression CLOSE
                     / Literal {SetMatchLiteral}
                     / Class {SetRange}
                     / DOT {SetMatchAny}
                     / Action {SetAction}
                     / BEGIN {CollectStart}
                     / END {CollectEnd}

     Identifier      <- < IdentStart IdentCont* > Spacing
     IdentStart      <- [a-zA-Z_]
     IdentCont       <- IdentStart / [0-9]
     Literal         <- ['] < ( !['] Char  )* > ['] Spacing
                      / ["] < ( !["] Char  )* > ["] Spacing
     Class           <- '[' < ( !']' Range )* > ']' Spacing
     Range           <- Char '-' Char / Char
     Char            <- '\\' [abefnrtv'"\[\]\\]
                      / '\\' [0-3][0-7][0-7]
                      / '\\' [0-7][0-7]?
                      / '\\' '-'
                      / !'\\' .
     LEFTARROW       <- '<-' Spacing
     SLASH           <- '/' Spacing
     AND             <- '&' Spacing
     NOT             <- '!' Spacing
     QUERY           <- '?' Spacing
     STAR            <- '*' Spacing
     PLUS            <- '+' Spacing
     OPEN            <- '(' Spacing
     CLOSE           <- ')' Spacing
     DOT             <- '.' Spacing
     Spacing         <- ( Space / Comment )*
     Comment         <- '#' ( !EndOfLine . )* EndOfLine
     Space           <- ' ' / '\t' / EndOfLine
     EndOfLine       <- '\r\n' / '\n' / '\r'
     EndOfFile       <- !.
     Action          <- '{' < [^}]* > '}' Spacing
     BEGIN           <- '<' Spacing
     END             <- '>' Spacing

-}
applyIfMany f list =
    case list of
        [] ->
            Nothing

        [ x ] ->
            Just x

        _ ->
            Just (f list)
