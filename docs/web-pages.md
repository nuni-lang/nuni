# Pages, forms and cookies

Proposed and built on 2026-12-27: the package [`nuni/html`](https://github.com/nuni-lang/html), forms and cookies in `Http`. `tally` uses all of it, `site` the
package.

```nuni
import Html exposing (Html, text)
import Html.Attributes as Attr


page : List Comment -> String
page comments =
    Html.document { language = "en", title = "Guests", head = [] }
        [ Html.main []
            [ Html.h1 [] [ text "Guests" ]
            , Html.ul [ Attr.class "comments" ] (List.map comment comments)
            , Html.form [ Attr.method "post", Attr.action "/comments" ]
                [ Html.input [ Attr.type "text", Attr.name "words", Attr.required True ]
                , Html.button [] [ text "Send" ]
                ]
            ]
        ]


comment : Comment -> Html
comment { author, words } =
    Html.li [] [ text (author ++ ": " ++ words) ]


create : Request -> Task Never Response
create request =
    (do
        form <- Http.readForm (Size.kilobytes 4) request
        save (Http.field "words" form |> Maybe.withDefault "")
        Task.succeed (Http.redirect "/")
    )
        |> Task.onError Task.succeed
```

## Html: Elm's, without the virtual DOM

What a page looks like in code is one of the best things in Elm, and nothing in it needs a browser: elements are functions, a part of a
page is a value, and all text is escaped. So the names and the shape are Elm's, and what comes out is HTML.

```nuni
type Html                                             -- Elm's `Html msg` without `msg`: nothing here gets messages

text : String -> Html                                 -- escaped
div, p, form, label, … : List Attribute -> List Html -> Html
input, br, img, … : List Attribute -> Html            -- those that hold nothing take no children
element : String -> List Attribute -> List Html -> Html
raw : String -> Html                                  -- markup as it is: from Markdown, or an SVG. Never a visitor's text
empty : Html
document : { language : String, title : String, head : List Html } -> List Html -> String
toString : Html -> String                             -- a part, for a script that puts it in a page

-- Html.Attributes

class, id, href, name, value, … : String -> Attribute
checked, disabled, required, … : Bool -> Attribute    -- absent if False
classList : List ( String, Bool ) -> Attribute
attribute : String -> String -> Attribute
```

Where it differs from Elm:

- No events, `map`, `lazy` or `keyed`: they are for a page that changes while it is open.
- `Attr.type`, not `type_`, as keywords are words where they mean nothing. `Html.main` too.
- `input` and its like take no children, as they cannot have any.
- `document` writes the doctype, the character set and the viewport, which all forget once.

**What is safe.** Text and values of attributes are escaped. `href`, `src`, `action` and the like leave out an address that
begins with `javascript:`, as Elm does, since escaping does not help there. `Html.script` and `Html.style` do not exist, as their text follows other
rules: a file does, or `raw`.

**How it is built.** `Html` is a value of a type, written at the end of one buffer when a page is done, however deep it is. That was
faster than functions that write, and five times as fast as Go's `html/template` ([numbers](perf-log.md)).

**Where it lives.** In a package, `nuni/html`, as [planned](native.md): it needs no C, has some 150 small functions, and grows at its own
pace. `Http.html` takes a `String` already, so other ways to make a page are as good.

**What it is called beside parsers.** Those are packages too, unless they need C. Formats for data (JSON, TOML, CSV) have `decode` and `encode`, to
types of the program. Those for documents (XML, Markdown) have `parse`, to a tree. HTML has elements named `select`, `map`, `object` and `data`,
so reading it is a module of its own, `Html.Parser`, whose `Node` is a tree and whose `toHtml` makes `Html` of one. `Parser` alone is
kept for writing one's own.

## Forms

```nuni
readForm : Size -> Request -> Task Response (List ( String, String ))
field : String -> List ( String, String ) -> Maybe String           -- the first of a name
fields : String -> List ( String, String ) -> List String           -- all, as of checkboxes
redirect : String -> Response                                       -- 303: what to answer to a form

-- Http.Client

withForm : List ( String, String ) -> Request -> Request
```

It is a list of pairs, as `Url.query` gives, in the form's order.

`readForm` **refuses what another site sent** (403): a page elsewhere can post a form with the visitor's cookies. Browsers say
where a form came from (`Sec-Fetch-Site`, or `Origin` in older ones and without HTTPS), so no hidden fields are needed. What is not a browser says neither,
and passes. `Origin` is compared with `Host`, so a proxy has to pass that on. Another part of the same domain counts as another site.
A form that other sites may send is read with `readText`.

## Cookies

```nuni
cookie : String -> Request -> Maybe String
withCookie : { name : String, value : String, lasts : Duration, secure : Bool } -> Response -> Response
withoutCookie : String -> Response -> Response
```

Always `HttpOnly`, `SameSite=Lax` and `Path=/`: scripts do not see it, and another site's form does not send it. `secure = True` keeps
it to HTTPS. It is asked for as neither answer is always right: a server behind a proxy with HTTPS wants it, and one in a home network without
HTTPS loses all its cookies by it. For others there is `withHeader "Set-Cookie"`.

`withoutCookie` sends an empty one that is over already, without `Secure`. A browser of the Chromium family then forgets one that had it too, over
HTTPS and on `localhost`; others have not been tried. A cookie whose name begins with `__` always gets `Secure`, as those names (`__Host-…`) mean that.

Names and values are written with `%` codes where a cookie cannot hold them, and read back so.

## Left out for now

- **Files in forms** (`multipart/form-data`). They can be large, so they come as a stream of parts, which is a design of its own. Next after this.
- Sessions: a random name in a cookie and a table, 20 lines in `tally`. Wait for a third program.
- Forms read into records, with what is wrong at each field: classes could do it as for JSON. First see what programs write.
- Pages sent while they are made. One in memory is small; `Http.stream` is there for the exception.
- Cookies the client keeps between requests.

## Programs

`tally` and `site` lose their own `Html`, and `tally` its cookies and its form read as a query.
