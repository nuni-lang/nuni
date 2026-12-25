module Url exposing (Url, toString)

{-| An address of the web.
-}

import Codec


type Url
    = Url String


instance Decode Url where
    decode =
        Codec.check fromString


fromString : String -> Result String Url
fromString text =
    if not (String.startsWith "http://" text || String.startsWith "https://" text) then
        Err "expected http:// or https://"

    else if String.any (\c -> Char.toCode c < 32 || Char.toCode c == 127) text then
        Err "a control character in the address"

    else
        Ok (Url text)


toString : Url -> String
toString (Url text) =
    text
