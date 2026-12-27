//! Diagnostic codes reported by the analyser (spec §6.12). Every code is
//! documented in `docs/reference/diagnostics/analyser.md`; a test below keeps
//! the two in sync.

// --- Names and scopes (E02xx) ---------------------------------------------

/// A reference to a symbol that is declared nowhere.
pub(crate) const NOT_DECLARED: &str = "B2C-E0201";
/// A variable used before the block that creates it.
pub(crate) const USED_BEFORE_DECLARATION: &str = "B2C-E0202";
/// A symbol used outside the part of the program where it exists.
pub(crate) const OUT_OF_SCOPE: &str = "B2C-E0203";
/// A symbol declared in a disabled block or a block that is not attached.
pub(crate) const UNAVAILABLE: &str = "B2C-E0204";
/// A reference to a local or parameter that C++ would resolve to another
/// symbol with the same name and has no way to qualify (a hidden global or
/// function is written `::name` instead, 06 §6.14.2).
pub(crate) const NAME_HIDDEN: &str = "B2C-E0205";
/// A reference to another module's definition that it does not share (W3:
/// functions in package F, types, globals and constants in T; until then,
/// any use of another module's definition).
pub(crate) const OTHER_MODULE: &str = "B2C-E0206";
/// A function used as a value, a variable called, or a function changed.
pub(crate) const WRONG_KIND: &str = "B2C-E0207";
/// Two variables or parameters with the same name in one scope.
pub(crate) const DUPLICATE_NAME: &str = "B2C-E0210";
/// Two functions with the same name in one module (from W2: two functions
/// one call cannot tell apart).
pub(crate) const DUPLICATE_FUNCTION: &str = "B2C-E0211";
/// Two declarations with the same symbol ID (a damaged file).
pub(crate) const DUPLICATE_SYMBOL_ID: &str = "B2C-E0212";
/// A non-shared name that is also a shared name of the same namespace, of
/// any module (w3-modules.md §2.1 with W3M-D10's program-wide rule).
pub(crate) const SHARED_NAME_CLASH: &str = "B2C-E0213";
/// A shared definition whose header part names a non-shared definition of
/// its module (w3-modules.md §1.9).
pub(crate) const NOT_SHARED_IN_HEADER: &str = "B2C-E0214";
/// A type or user namespace whose name a nominated namespace declares where
/// it is referred to (`list`, `pair`, `chrono`; 06 §6.14.7).
pub(crate) const NOMINATED_NAME: &str = "B2C-E0215";
/// A name typed in a slot that C++'s unqualified lookup finds several
/// entities for (06 §6.14.11): stored as a `text` token, so the slot is a
/// draft.
pub(crate) const AMBIGUOUS_NAME: &str = "B2C-E0216";
/// *namespace* blocks nested more deeply than `MAX_NAMESPACE_DEPTH`
/// (w3-modules.md §2.10).
pub(crate) const NAMESPACE_TOO_DEEP: &str = "B2C-E0219";
/// A name that is not a valid C++ identifier for user code.
pub(crate) const INVALID_NAME: &str = "B2C-E0220";
/// A module whose name starts with `b2c`, which is kept for the files
/// Blocks2Cpp writes (modules.md §2).
pub(crate) const RESERVED_MODULE_NAME: &str = "B2C-E0221";

// --- Types and conversions (E03xx) -----------------------------------------

/// A value of the wrong type that cannot be converted.
pub(crate) const CONVERSION: &str = "B2C-E0301";
/// An operator used with operands it does not accept.
pub(crate) const BAD_OPERANDS: &str = "B2C-E0302";
/// `+` used on text (the join block is needed).
pub(crate) const TEXT_PLUS: &str = "B2C-E0303";
/// `%` (mod) used with decimal numbers.
pub(crate) const MOD_DECIMAL: &str = "B2C-E0304";
/// A function that gives back nothing used as a value.
pub(crate) const NO_VALUE: &str = "B2C-E0305";
/// A call with the wrong number of arguments.
pub(crate) const ARGUMENT_COUNT: &str = "B2C-E0306";
/// An editable parameter given something other than a matching variable.
pub(crate) const EDITABLE_ARGUMENT: &str = "B2C-E0307";
/// A change to a constant, a loop counter or a read-only parameter.
pub(crate) const NOT_ASSIGNABLE: &str = "B2C-E0308";
/// An `auto` variable without a starting value.
pub(crate) const AUTO_WITHOUT_VALUE: &str = "B2C-E0309";
/// Text that is not a valid number.
pub(crate) const BAD_NUMBER: &str = "B2C-E0310";
/// The two values of a conditional value have incompatible types.
pub(crate) const BRANCH_TYPES: &str = "B2C-E0311";
/// Text or a character value that cannot be used as a literal.
pub(crate) const BAD_LITERAL: &str = "B2C-E0312";
/// A type that must be comparable is not: a set's or a priority queue's
/// items, a map's keys, or a field of a struct ticked *comparable*.
pub(crate) const NOT_COMPARABLE: &str = "B2C-E0313";
/// A value that must be printable is not (*print*, *join*), or a field of a
/// struct ticked *printable*.
pub(crate) const NOT_PRINTABLE: &str = "B2C-E0314";
/// A block that takes its type from its place, in a place that gives none.
pub(crate) const NO_PLACE_TYPE: &str = "B2C-E0315";
/// A whole-number division or `mod` by a constant zero (L10).
pub(crate) const DIVISION_BY_ZERO: &str = "B2C-E0316";

// --- Structure and flow (E04xx) --------------------------------------------

/// `break` or `continue` outside a loop, or a `break` whose nearest loop or
/// switch is a switch (w2.md §2.9).
pub(crate) const OUTSIDE_LOOP: &str = "B2C-E0401";
/// *throw the error again* outside a catch part (w2.md §2.5).
pub(crate) const RETHROW_OUTSIDE_CATCH: &str = "B2C-E0402";
/// A `return` without the value it needs.
pub(crate) const RETURN_NEEDS_VALUE: &str = "B2C-E0403";
/// A `return` with a value in a function that gives back nothing.
pub(crate) const RETURN_HAS_VALUE: &str = "B2C-E0404";
/// No `when program starts` block.
pub(crate) const NO_MAIN: &str = "B2C-E0405";
/// More than one `when program starts` block.
pub(crate) const MANY_MAINS: &str = "B2C-E0406";
/// A function that can reach its end without returning a value.
pub(crate) const MISSING_RETURN: &str = "B2C-E0410";
/// Structs that hold each other by value (w2.md §2.2).
pub(crate) const STRUCT_CYCLE: &str = "B2C-E0420";
/// Any other cycle of the declaration graph, such as two globals set from
/// each other (modules.md §4.3).
pub(crate) const DECLARATION_CYCLE: &str = "B2C-E0421";
/// Modules whose headers would include each other when no cycle of
/// definitions explains it (w3-modules.md §2.2).
pub(crate) const HEADER_CYCLE: &str = "B2C-E0422";
/// A global set before the program starts from another module's global
/// that C++ may not have set yet (modules.md §4.4).
pub(crate) const INIT_ACROSS_MODULES: &str = "B2C-E0423";
/// A value that must be fixed when the program is built is not: a `case`
/// label, or the condition of *check at compile time* (w2.md §2.9).
pub(crate) const NOT_CONSTANT: &str = "B2C-E0424";
/// Two `case` labels of one switch with the same value.
pub(crate) const DUPLICATE_CASE: &str = "B2C-E0425";
/// A parameter without a default value after one with a default (w2.md
/// §2.8).
pub(crate) const DEFAULT_ORDER: &str = "B2C-E0426";
/// *go on into the next case* that is not the last block of a case, or is
/// in the last part of a switch.
pub(crate) const MISPLACED_FALLTHROUGH: &str = "B2C-E0427";
/// *check at compile time* whose condition is `false`.
pub(crate) const CHECK_FAILED: &str = "B2C-E0428";
/// A block that lacks a value, name or setting the analyser needs.
pub(crate) const INCOMPLETE_BLOCK: &str = "B2C-E0430";
/// Blocks nested more deeply than the analyser supports.
pub(crate) const TOO_DEEP: &str = "B2C-E0431";
/// An expression slot that does not follow the expression grammar.
pub(crate) const SLOT_SYNTAX: &str = "B2C-E0440";
/// An unfinished expression slot (a draft, or unrecognised text).
pub(crate) const SLOT_DRAFT: &str = "B2C-E0441";
/// An expression slot with too many tokens.
pub(crate) const SLOT_TOO_LONG: &str = "B2C-E0442";
/// An expression slot nested too deeply.
pub(crate) const SLOT_TOO_DEEP: &str = "B2C-E0443";
/// A `.` in an expression slot naming no field of the value before it.
pub(crate) const NO_SUCH_FIELD: &str = "B2C-E0444";
/// A member function in an expression slot that slots cannot call yet.
pub(crate) const NOT_A_SLOT_MEMBER: &str = "B2C-E0445";

// --- Lints (W05xx / I05xx) and literal overflow ----------------------------

/// A declaration that hides another one with the same name.
pub(crate) const SHADOWING: &str = "B2C-W0501";
/// A statement that can never run.
pub(crate) const UNREACHABLE: &str = "B2C-W0502";
/// A variable used before it is given a value.
pub(crate) const USE_BEFORE_ASSIGNMENT: &str = "B2C-W0503";
/// A block left on the canvas outside `when program starts` and every
/// function: parked, so it does not run (ADR-0012).
pub(crate) const PARKED: &str = "B2C-W0505";
/// A decimal division by a constant zero, or a constant decimal calculation
/// too large for a `double`: the result is infinity or NaN (L10).
pub(crate) const NOT_FINITE: &str = "B2C-W0506";
/// A catch part that never runs: an earlier part catches the same error or
/// a base of it (w2.md §2.5).
pub(crate) const UNREACHABLE_CATCH: &str = "B2C-W0507";
/// A switch on an enum, without a default part, that has no case for some
/// of its values (w2.md §2.9).
pub(crate) const MISSING_CASES: &str = "B2C-W0508";
/// Integer division where a decimal result is expected.
pub(crate) const INTEGER_DIVISION: &str = "B2C-W0510";
/// `==` or `!=` on decimal numbers.
pub(crate) const FLOAT_EQUALITY: &str = "B2C-W0511";
/// A `forever` loop that nothing can leave.
pub(crate) const ENDLESS_LOOP: &str = "B2C-I0513";
/// A numeric literal that does not fit its type, or a constant whole-number
/// calculation or conversion whose result does not fit an `int` (L10).
pub(crate) const LITERAL_OVERFLOW: &str = "B2C-E0517";
/// A conversion that can lose information.
pub(crate) const NARROWING: &str = "B2C-W0518";
/// True/false values and numbers mixed.
pub(crate) const BOOL_NUMBER: &str = "B2C-W0519";
/// A block comment too long to keep.
pub(crate) const COMMENT_DROPPED: &str = "B2C-W0521";
/// A `for` loop step that is zero or negative.
pub(crate) const BAD_STEP: &str = "B2C-W0522";
/// A *use namespace* block that another source already covers
/// (06 §6.14.3 rule 5).
pub(crate) const NAMESPACE_IN_USE: &str = "B2C-I0523";

// --- Generating C++ (E07xx), reported by the analyser ----------------------
//
// Documented in `generator.md` beside `B2C-E0701` and `B2C-E0702`. A block
// that needs a newer standard than the project's and has no older form is
// the catalog stage's `B2C-E0703` (`b2c-catalog`, from the catalog's
// `requires`, w4-editor-tools.md §6.1; none of the core catalog's: *format
// … with* has one, 03 §3.7.4); the analyser reports it for a namespace
// field's value, which the catalog cannot see.

/// A *use namespace* block naming a standard sub-namespace newer than the
/// project's standard: `std::numbers`, `std::ranges` or `std::views` in
/// C++17 (06 §6.14.3 rule 6).
pub(crate) const NEWER_STANDARD: &str = "B2C-E0703";

#[cfg(test)]
pub(crate) const ALL: &[&str] = &[
    NOT_DECLARED,
    USED_BEFORE_DECLARATION,
    OUT_OF_SCOPE,
    UNAVAILABLE,
    NAME_HIDDEN,
    OTHER_MODULE,
    WRONG_KIND,
    DUPLICATE_NAME,
    DUPLICATE_FUNCTION,
    DUPLICATE_SYMBOL_ID,
    SHARED_NAME_CLASH,
    NOT_SHARED_IN_HEADER,
    NOMINATED_NAME,
    AMBIGUOUS_NAME,
    NAMESPACE_TOO_DEEP,
    INVALID_NAME,
    RESERVED_MODULE_NAME,
    CONVERSION,
    BAD_OPERANDS,
    TEXT_PLUS,
    MOD_DECIMAL,
    NO_VALUE,
    ARGUMENT_COUNT,
    EDITABLE_ARGUMENT,
    NOT_ASSIGNABLE,
    AUTO_WITHOUT_VALUE,
    BAD_NUMBER,
    BRANCH_TYPES,
    BAD_LITERAL,
    NOT_COMPARABLE,
    NOT_PRINTABLE,
    NO_PLACE_TYPE,
    DIVISION_BY_ZERO,
    OUTSIDE_LOOP,
    RETHROW_OUTSIDE_CATCH,
    RETURN_NEEDS_VALUE,
    RETURN_HAS_VALUE,
    NO_MAIN,
    MANY_MAINS,
    MISSING_RETURN,
    STRUCT_CYCLE,
    DECLARATION_CYCLE,
    HEADER_CYCLE,
    INIT_ACROSS_MODULES,
    NOT_CONSTANT,
    DUPLICATE_CASE,
    DEFAULT_ORDER,
    MISPLACED_FALLTHROUGH,
    CHECK_FAILED,
    INCOMPLETE_BLOCK,
    TOO_DEEP,
    SLOT_SYNTAX,
    SLOT_DRAFT,
    SLOT_TOO_LONG,
    SLOT_TOO_DEEP,
    NO_SUCH_FIELD,
    NOT_A_SLOT_MEMBER,
    SHADOWING,
    UNREACHABLE,
    USE_BEFORE_ASSIGNMENT,
    PARKED,
    NOT_FINITE,
    UNREACHABLE_CATCH,
    MISSING_CASES,
    INTEGER_DIVISION,
    FLOAT_EQUALITY,
    ENDLESS_LOOP,
    LITERAL_OVERFLOW,
    NARROWING,
    BOOL_NUMBER,
    COMMENT_DROPPED,
    BAD_STEP,
    NAMESPACE_IN_USE,
    NEWER_STANDARD,
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ALL;

    const REFERENCE: &str = include_str!("../../../docs/reference/diagnostics/analyser.md");
    /// The reference of the codes of generating C++ (`B2C-E07xx`), which the
    /// analyser reports too when it can tell before generating
    /// (`B2C-E0703`). Read when the test runs, so that the WebAssembly
    /// core's build inputs need not list it.
    fn generator_reference() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/reference/diagnostics/generator.md"
        );
        std::fs::read_to_string(path).expect("generator.md")
    }

    #[test]
    fn codes_are_unique_and_well_formed() {
        let unique: BTreeSet<&str> = ALL.iter().copied().collect();
        assert_eq!(unique.len(), ALL.len(), "duplicate code");
        for code in ALL {
            let rest = code.strip_prefix("B2C-").expect("prefix");
            let (letter, digits) = rest.split_at(1);
            assert!(["E", "W", "I"].contains(&letter), "{code}");
            assert!(
                digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()),
                "{code}"
            );
        }
    }

    #[test]
    fn every_code_is_documented() {
        let generator = generator_reference();
        for code in ALL {
            let documented = if code.starts_with("B2C-E07") {
                generator.contains(&format!("## {code}:"))
            } else {
                REFERENCE.contains(&format!("## {code} "))
            };
            assert!(
                documented,
                "{code} is not documented in analyser.md or generator.md"
            );
        }
        // And nothing documented is unknown.
        for line in REFERENCE.lines() {
            if let Some(code) = line.strip_prefix("## B2C-") {
                let code = format!("B2C-{}", code.split_whitespace().next().unwrap_or_default());
                assert!(
                    ALL.contains(&code.as_str()),
                    "{code} is documented but never reported"
                );
            }
        }
    }
}
