//! The closed table of library names an expression slot may use
//! (docs/plans/m3-contracts/expr-slots.md §2.1, §2.5, decision EXP-4): the
//! C++ names of the milestone M3 blocks that a typed expression can stand
//! for. A slot stores each as one `kw` token, with its qualified spelling
//! for a free function (`std::sqrt`) and plain after `.` for a member
//! (`size`). The editor's lexer has the same table
//! (`packages/blockly-ext/src/slots/library.ts`), and a test holds the two
//! equal.

/// The member functions a slot may call after `.`, by their plain names,
/// with the number of values each takes: `size`, `length`, `empty`,
/// `front` and `top` none, `at` and `contains` one, `substr` two.
pub(crate) const MEMBERS: [(&str, usize); 8] = [
    ("size", 0),
    ("length", 0),
    ("empty", 0),
    ("at", 1),
    ("front", 0),
    ("top", 0),
    ("contains", 1),
    ("substr", 2),
];

/// The member of the table named `name`, with its own `&'static str` and
/// the number of values it takes.
pub(crate) fn member(name: &str) -> Option<(&'static str, usize)> {
    MEMBERS.iter().copied().find(|(member, _)| *member == name)
}
