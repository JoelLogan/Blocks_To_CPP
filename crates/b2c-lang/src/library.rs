//! The closed table of library names an expression slot may use
//! (docs/plans/m3-contracts/expr-slots.md §2.1, §2.5, decision EXP-4): the
//! C++ names of the milestone M3 blocks that a typed expression can stand
//! for. A slot stores each as one `kw` token, with its qualified spelling
//! for a free function (`std::sqrt`) and plain after `.` for a member
//! (`size`). The editor's lexer has the same table
//! (`packages/blockly-ext/src/slots/library.ts`), and a test holds the two
//! equal.

use b2c_ir::sast::MathOp;

/// What a free function of the table stands for: the node of the block
/// that writes the same C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibFn {
    /// A function of *%FN of %VALUE* (`math.fn`), giving a `double`.
    Math(MathOp),
    /// *absolute value* (`math.abs`), of the type of its value.
    Abs,
    /// A function of *%FN of %A and %B* (`math.fn_two`), giving a `double`.
    Math2(MathOp),
    /// *larger* or *smaller* (`math.minmax`), of the arithmetic type of its
    /// values.
    MinMax(MathOp),
    /// *kept between* (`math.clamp`), of the arithmetic type of its values.
    Clamp,
    /// *as text* (`text.as_text`).
    ToString,
    /// *as number* to `int` (`text.to_number`).
    Stoi,
    /// *as number* to `double` (`text.to_number`).
    Stod,
}

impl LibFn {
    /// How many values the function takes.
    pub(crate) const fn takes(self) -> usize {
        match self {
            Self::Math(_) | Self::Abs | Self::ToString | Self::Stoi | Self::Stod => 1,
            Self::Math2(_) | Self::MinMax(_) => 2,
            Self::Clamp => 3,
        }
    }
}

/// The free functions a slot may call, by their qualified names.
pub(crate) const FUNCTIONS: [(&str, LibFn); 24] = [
    ("std::sqrt", LibFn::Math(MathOp::Sqrt)),
    ("std::cbrt", LibFn::Math(MathOp::Cbrt)),
    ("std::exp", LibFn::Math(MathOp::Exp)),
    ("std::log", LibFn::Math(MathOp::Log)),
    ("std::log10", LibFn::Math(MathOp::Log10)),
    ("std::sin", LibFn::Math(MathOp::Sin)),
    ("std::cos", LibFn::Math(MathOp::Cos)),
    ("std::tan", LibFn::Math(MathOp::Tan)),
    ("std::asin", LibFn::Math(MathOp::Asin)),
    ("std::acos", LibFn::Math(MathOp::Acos)),
    ("std::atan", LibFn::Math(MathOp::Atan)),
    ("std::floor", LibFn::Math(MathOp::Floor)),
    ("std::ceil", LibFn::Math(MathOp::Ceil)),
    ("std::round", LibFn::Math(MathOp::Round)),
    ("std::abs", LibFn::Abs),
    ("std::pow", LibFn::Math2(MathOp::Pow)),
    ("std::atan2", LibFn::Math2(MathOp::Atan2)),
    ("std::hypot", LibFn::Math2(MathOp::Hypot)),
    ("std::min", LibFn::MinMax(MathOp::Min)),
    ("std::max", LibFn::MinMax(MathOp::Max)),
    ("std::clamp", LibFn::Clamp),
    ("std::to_string", LibFn::ToString),
    ("std::stoi", LibFn::Stoi),
    ("std::stod", LibFn::Stod),
];

/// The library types a slot may name (in a cast's `< >`).
pub(crate) const TYPES: [&str; 1] = ["std::string"];

/// The free function of the table named `name` (qualified), with its own
/// `&'static str`.
pub(crate) fn function(name: &str) -> Option<(&'static str, LibFn)> {
    FUNCTIONS.iter().copied().find(|(function, _)| *function == name)
}

/// Whether `std::<name>` is a free function or type of the table: what a
/// plain `name` typed in a slot finds where `std` is nominated.
pub(crate) fn is_std_name(name: &str) -> bool {
    let qualified = format!("std::{name}");
    function(&qualified).is_some() || TYPES.contains(&qualified.as_str())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of one exported array of `library.ts` (`export const
    /// NAME: … = [ … ];`): each `name: '…'` of its entries, or each quoted
    /// text of a list of texts.
    fn ts_names(source: &str, array: &str) -> Vec<String> {
        let start = source
            .find(&format!("export const {array}:"))
            .unwrap_or_else(|| panic!("{array} in library.ts"));
        let body = &source[start..];
        let open = body.find("= [").expect("array") + 3;
        let close = body[open..].find("];").expect("end of array") + open;
        let items = &body[open..close];
        let quoted: Vec<String> = items.split('\'').skip(1).step_by(2).map(str::to_owned).collect();
        if items.contains("name:") {
            // `{ name: 'std::sqrt', block: 'math.fn', option: 'sqrt' }`:
            // the text after each `name:`.
            items
                .split("name:")
                .skip(1)
                .filter_map(|entry| entry.split('\'').nth(1).map(str::to_owned))
                .collect()
        } else {
            quoted
        }
    }

    /// The editor's lexer and the parser read the same closed table
    /// (expr-slots.md §2.1).
    #[test]
    fn the_table_is_the_editors() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/blockly-ext/src/slots/library.ts"
        );
        let source = std::fs::read_to_string(path).expect("library.ts");
        let functions: Vec<&str> = FUNCTIONS.iter().map(|(name, _)| *name).collect();
        assert_eq!(ts_names(&source, "LIBRARY_FUNCTIONS"), functions);
        let members: Vec<&str> = MEMBERS.iter().map(|(name, _)| *name).collect();
        assert_eq!(ts_names(&source, "LIBRARY_MEMBERS"), members);
        assert_eq!(ts_names(&source, "LIBRARY_TYPES"), TYPES);
    }

    #[test]
    fn functions_are_their_blocks_options() {
        for (name, function) in FUNCTIONS {
            if let LibFn::Math(op) | LibFn::Math2(op) | LibFn::MinMax(op) = function {
                assert_eq!(op.cpp_name(), name);
            }
        }
        assert_eq!(
            function("std::sqrt"),
            Some(("std::sqrt", LibFn::Math(MathOp::Sqrt)))
        );
        assert_eq!(function("sqrt"), None);
        assert_eq!(member("size"), Some(("size", 0)));
        assert_eq!(member("reserve"), None);
    }
}
