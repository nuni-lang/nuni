"""Files that this compiler reads or lays out differently on purpose, by their names."""

ON_PURPOSE = {
    # A carriage return by itself counts as nothing, everywhere.
    "expr-paren-negation-cr.nuni", "expr-prefix-negation-cr.nuni", "expr-paren-operator-cr-close.nuni",
    # `infix` outside of the library is a mistake for `Meaning.Resolve`, so that the library can be read as well.
    "infix-outside-kernel.nuni", "Infix.nuni", "Ops.nuni", "Basics.nuni", "List.nuni",
    # `::--` is one operator. The Rust compiler reads it so, and lays it out as `::` and a comment.
    "expr-operator-with-comment-chars.nuni",
    # There is no limit of 512 levels.
    "nesting-limit.nuni",
    # `(..)` has no spaces inside, also with a comment there.
    "comment-after-dotdot.nuni",
}
