//! Type rules (spec §3.5.3, §6.6; types.md §1.6), as pure functions.
//!
//! The rules approximate C++: an error is reported only when g++ would reject
//! the code (or the generated code would certainly not mean what the blocks
//! say); legal but suspicious code gets a warning. [`Type::Error`] is
//! compatible with everything so that one mistake is reported once. A
//! library or user type converts only to itself; a class of types (types.md
//! §1.3) is decided by [`Type::is_in`], and by [`check_accepts`] for a
//! catalog input's `check`.

use b2c_ir::sast::Expr;
use b2c_ir::sast::{BinaryOp, ExprKind};
use b2c_ir::types::{Type, TypeClass, TypeFacts};

/// How a value of one type converts to another when it initialises a
/// variable, is passed as an argument or is returned (spec §3.5.3).
///
/// This is the analyser's own rule for those sites, published so that the
/// editor's connection checker refuses exactly what the analyser reports as
/// an error: only [`Conversion::Invalid`] is an error (`B2C-E0301`, or
/// `B2C-E0305` for a value that is `void`); [`Conversion::Narrowing`]
/// (`B2C-W0518`) and [`Conversion::BoolNumber`] (`B2C-W0519`) are warnings;
/// the others are silent.
///
/// Other sites differ. `set` (assignment) uses this rule but also accepts a
/// `char` for a `std::string` variable, as C++ does (`s = 'a';` compiles,
/// `std::string s = 'a';` does not), although [`conversion`] calls that
/// [`Conversion::Invalid`]. `change by` has rules of its own, and an input
/// with a catalog check class (such as the `text` prompt of `ask`) follows
/// that class, not this rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Conversion {
    /// The same type, or [`Type::Error`] on either side: the error is already
    /// reported where that value came from, so nothing more is said.
    Same,
    /// A safe implicit conversion: `int` → `double`, `char` → `int` or
    /// `double`.
    Widening,
    /// An implicit conversion that can lose information: `double` → `int` or
    /// `char`, `int` → `char`. Legal, but warned about.
    Narrowing,
    /// Between `bool` and a number (`int`, `double` or `char`), either way.
    /// Legal, but suspicious, so warned about.
    BoolNumber,
    /// Not possible: text to or from any other type, `void` (a missing
    /// value) to or from any other type, and a library or user type to or
    /// from any other type.
    Invalid,
}

impl Conversion {
    /// Every conversion, from the most to the least permissive.
    pub const ALL: [Self; 5] = [
        Self::Same,
        Self::Widening,
        Self::Narrowing,
        Self::BoolNumber,
        Self::Invalid,
    ];

    /// The name the editor uses for it in JSON: `same`, `widening`,
    /// `narrowing`, `boolNumber` or `invalid`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Widening => "widening",
            Self::Narrowing => "narrowing",
            Self::BoolNumber => "boolNumber",
            Self::Invalid => "invalid",
        }
    }

    /// Whether the analyser reports this conversion as an error.
    pub const fn is_error(self) -> bool {
        matches!(self, Self::Invalid)
    }
}

/// The conversion from a value of type `from` to a place of type `to`.
///
/// Numbers are `int`, `double` and `char`. In order:
///
/// 1. [`Type::Error`] on either side, or the same type on both: `Same`.
/// 2. `bool` to a number, or a number to `bool`: `BoolNumber`.
/// 3. `int` or `char` to `double`, `char` to `int`: `Widening`.
/// 4. `double` to `int` or `char`, `int` to `char`: `Narrowing`.
/// 5. Anything else (text with any other type, `void` with any other type):
///    `Invalid`.
///
/// A library or user type (`std::vector<int>`, `Student`) converts only to
/// the same type, by rule 1 (types are equal structurally), and is
/// `Invalid` otherwise, by rule 5: no rule needs an arm of its own for them.
///
/// ```
/// use b2c_ir::Type;
/// use b2c_lang::{Conversion, conversion};
///
/// assert_eq!(conversion(&Type::Int, &Type::Double), Conversion::Widening);
/// assert_eq!(conversion(&Type::Double, &Type::Int), Conversion::Narrowing);
/// assert_eq!(conversion(&Type::String, &Type::Int), Conversion::Invalid);
/// assert_eq!(conversion(&Type::Error, &Type::String), Conversion::Same);
/// // Not for initialising; `set` accepts it anyway (see [`Conversion`]).
/// assert_eq!(conversion(&Type::Char, &Type::String), Conversion::Invalid);
/// ```
pub fn conversion(from: &Type, to: &Type) -> Conversion {
    use Type as T;
    match (from, to) {
        (T::Error, _) | (_, T::Error) => Conversion::Same,
        (a, b) if a == b => Conversion::Same,
        (T::Bool, T::Int | T::Double | T::Char) | (T::Int | T::Double | T::Char, T::Bool) => {
            Conversion::BoolNumber
        }
        (T::Int | T::Char, T::Double) | (T::Char, T::Int) => Conversion::Widening,
        (T::Double, T::Int | T::Char) | (T::Int, T::Char) => Conversion::Narrowing,
        _ => Conversion::Invalid,
    }
}

/// [`conversion`] where a value is assigned (a catalog input with
/// `assign = true`, as in `set`): also `char` to `std::string`, as
/// [`Conversion::Widening`] (`s = 'a';` compiles, `std::string s = 'a';`
/// does not).
///
/// ```
/// use b2c_ir::Type;
/// use b2c_lang::{Conversion, assignment};
///
/// assert_eq!(assignment(&Type::Char, &Type::String), Conversion::Widening);
/// assert_eq!(assignment(&Type::Int, &Type::String), Conversion::Invalid);
/// ```
pub fn assignment(from: &Type, to: &Type) -> Conversion {
    match (from, to) {
        (Type::Char, Type::String) => Conversion::Widening,
        _ => conversion(from, to),
    }
}

/// Whether an input whose `check` is `class` accepts a value of type `ty`
/// (types.md §1.3): `bool`, `integer` and `number` by conversion (to `bool`,
/// `int` and `double`, without [`Conversion::Invalid`]), so a `double` count
/// stays the warning `B2C-W0518`; `any` every type but `void`; the other
/// classes by membership ([`Type::is_in`]). `None` when it is not known.
///
/// ```
/// use b2c_ir::Type;
/// use b2c_ir::types::{NoFacts, TypeClass};
/// use b2c_lang::check_accepts;
///
/// assert_eq!(check_accepts(TypeClass::Integer, &Type::Double, &NoFacts), Some(true));
/// assert_eq!(check_accepts(TypeClass::Text, &Type::Int, &NoFacts), Some(false));
/// ```
pub fn check_accepts(class: TypeClass, ty: &Type, facts: &dyn TypeFacts) -> Option<bool> {
    let converts = |to: &Type| !conversion(ty, to).is_error();
    match class {
        TypeClass::Bool => Some(converts(&Type::Bool)),
        TypeClass::Integer => Some(converts(&Type::Int)),
        TypeClass::Number => Some(converts(&Type::Double)),
        TypeClass::Any => Some(*ty != Type::Void),
        _ => ty.is_in(class, facts),
    }
}

/// Whether a type is an integer type in C++ terms (`bool` included).
pub(crate) fn is_integral(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Char | Type::Bool)
}

/// Whether a variable of this type is a scalar that holds garbage-free but
/// meaningless zero when declared without a value.
pub(crate) fn is_scalar(ty: &Type) -> bool {
    matches!(ty, Type::Int | Type::Double | Type::Char | Type::Bool)
}

/// Whether `lhs + rhs` joins text (L16, types.md §11.1): one side is
/// `std::string` and the other `std::string` or `char`, which C++'s
/// `operator+` for `std::string` takes in either order. The result is a
/// `std::string`. Two `char`s are not text: C++ adds their codes as `int`s.
/// The generator turns the left side into a `std::string` when neither side
/// is one in C++ (two literals, or a literal and a character), so the C++ is
/// valid in every case this accepts.
pub(crate) fn joins_text(lhs: &Type, rhs: &Type) -> bool {
    let text = |ty: &Type| matches!(ty, Type::String | Type::Char);
    (*lhs == Type::String || *rhs == Type::String) && text(lhs) && text(rhs)
}

/// The type of an arithmetic result after the usual promotions.
pub(crate) fn arithmetic_result(lhs: &Type, rhs: &Type) -> Type {
    if *lhs == Type::Double || *rhs == Type::Double {
        Type::Double
    } else {
        Type::Int
    }
}

/// Whether an expression divides two integers (so the result is truncated).
pub(crate) fn is_integer_division(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Binary { op: BinaryOp::Div, lhs, rhs } if is_integral(&lhs.ty) && is_integral(&rhs.ty))
}

/// Classes of binary operators that share their typing rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpClass {
    /// `+ - * /`.
    Arithmetic,
    /// `%`.
    Remainder,
    /// `< <= > >=`.
    Ordering,
    /// `== !=`.
    Equality,
    /// `&& ||`.
    Logical,
    /// `& ^ | << >>`, on whole numbers only.
    Bitwise,
}

/// The class of a binary operator.
pub(crate) fn op_class(op: BinaryOp) -> OpClass {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => OpClass::Arithmetic,
        BinaryOp::Mod => OpClass::Remainder,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => OpClass::Ordering,
        BinaryOp::Eq | BinaryOp::Ne => OpClass::Equality,
        BinaryOp::And | BinaryOp::Or => OpClass::Logical,
        BinaryOp::BitAnd | BinaryOp::BitXor | BinaryOp::BitOr | BinaryOp::Shl | BinaryOp::Shr => {
            OpClass::Bitwise
        }
    }
}

/// How an operator reads in a message ("add", "compare", …).
pub(crate) fn op_verb(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "add",
        BinaryOp::Sub => "subtract",
        BinaryOp::Mul => "multiply",
        BinaryOp::Div => "divide",
        BinaryOp::Mod => "take the remainder of",
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::Eq | BinaryOp::Ne => "compare",
        BinaryOp::And | BinaryOp::Or => "combine",
        BinaryOp::BitAnd | BinaryOp::BitXor | BinaryOp::BitOr => "combine the bits of",
        BinaryOp::Shl | BinaryOp::Shr => "shift the bits of",
    }
}

/// The C++ spelling of an operator, for messages.
pub(crate) fn op_symbol(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Mod => "%",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::Eq => "==",
        BinaryOp::Ne => "!=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
        BinaryOp::BitAnd => "&",
        BinaryOp::BitXor => "^",
        BinaryOp::BitOr => "|",
        BinaryOp::Shl => "<<",
        BinaryOp::Shr => ">>",
    }
}

/// The common type of the two values of a conditional, if they have one.
/// `Ok((ty, suspicious))`: `suspicious` is true when a `bool` is mixed with a number.
pub(crate) fn conditional_result(a: &Type, b: &Type) -> Result<(Type, bool), ()> {
    use Type as T;
    match (a, b) {
        (T::Error, _) | (_, T::Error) => Ok((T::Error, false)),
        (x, y) if x == y && *x != T::Void => Ok((x.clone(), false)),
        (T::Int | T::Double | T::Char, T::Int | T::Double | T::Char) => Ok((arithmetic_result(a, b), false)),
        (T::Bool, T::Int | T::Double | T::Char) | (T::Int | T::Double | T::Char, T::Bool) => {
            Ok((arithmetic_result(a, b), true))
        }
        _ => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use b2c_ir::ids::{BlockId, ModuleId};
    use b2c_ir::sast::Origin;
    use b2c_ir::text::NumLit;

    const ALL: [Type; 7] = [
        Type::Void,
        Type::Bool,
        Type::Char,
        Type::Int,
        Type::Double,
        Type::String,
        Type::Error,
    ];

    #[test]
    fn conversions() {
        use Conversion as C;
        let cases = [
            (Type::Int, Type::Int, C::Same),
            (Type::Int, Type::Double, C::Widening),
            (Type::Char, Type::Double, C::Widening),
            (Type::Char, Type::Int, C::Widening),
            (Type::Double, Type::Int, C::Narrowing),
            (Type::Double, Type::Char, C::Narrowing),
            (Type::Int, Type::Char, C::Narrowing),
            (Type::Bool, Type::Int, C::BoolNumber),
            (Type::Double, Type::Bool, C::BoolNumber),
            (Type::String, Type::Int, C::Invalid),
            (Type::Int, Type::String, C::Invalid),
            (Type::Char, Type::String, C::Invalid),
            (Type::Bool, Type::String, C::Invalid),
            (Type::Void, Type::Int, C::Invalid),
            (Type::Error, Type::String, C::Same),
            (Type::String, Type::Error, C::Same),
        ];
        for (from, to, expected) in cases {
            assert_eq!(conversion(&from, &to), expected, "{from:?} -> {to:?}");
        }
        for t in &ALL {
            assert_eq!(conversion(t, t), C::Same);
            assert_eq!(conversion(t, &Type::Error), C::Same);
        }
    }

    #[test]
    fn library_and_user_types_convert_only_to_themselves() {
        use b2c_ir::ids::SymbolId;
        use b2c_ir::types::LibType;
        let list = |of: Type| Type::lib(LibType::Vector, vec![of]).expect("type");
        let named = |id: &str| Type::Named(SymbolId::new(id).expect("id"));
        let cases = [
            (list(Type::Int), list(Type::Int), Conversion::Same),
            (list(Type::Int), list(Type::Double), Conversion::Invalid),
            (list(Type::Int), Type::Int, Conversion::Invalid),
            (Type::Int, list(Type::Int), Conversion::Invalid),
            (named("sym_a"), named("sym_a"), Conversion::Same),
            (named("sym_a"), named("sym_b"), Conversion::Invalid),
            (named("sym_a"), Type::Bool, Conversion::Invalid),
            (list(named("sym_a")), Type::Error, Conversion::Same),
        ];
        for (from, to, expected) in cases {
            assert_eq!(conversion(&from, &to), expected, "{from:?} -> {to:?}");
            assert_eq!(assignment(&from, &to), expected, "{from:?} = {to:?}");
        }
        assert_eq!(
            conditional_result(&list(Type::Int), &list(Type::Int)),
            Ok((list(Type::Int), false))
        );
        assert_eq!(conditional_result(&list(Type::Int), &list(Type::Char)), Err(()));
    }

    #[test]
    fn conditionals() {
        assert_eq!(conditional_result(&Type::Int, &Type::Int), Ok((Type::Int, false)));
        assert_eq!(
            conditional_result(&Type::Int, &Type::Double),
            Ok((Type::Double, false))
        );
        assert_eq!(
            conditional_result(&Type::Char, &Type::Char),
            Ok((Type::Char, false))
        );
        assert_eq!(
            conditional_result(&Type::Char, &Type::Int),
            Ok((Type::Int, false))
        );
        assert_eq!(conditional_result(&Type::Bool, &Type::Int), Ok((Type::Int, true)));
        assert_eq!(
            conditional_result(&Type::String, &Type::String),
            Ok((Type::String, false))
        );
        assert_eq!(conditional_result(&Type::String, &Type::Char), Err(()));
        assert_eq!(conditional_result(&Type::Void, &Type::Void), Err(()));
        assert_eq!(
            conditional_result(&Type::Error, &Type::String),
            Ok((Type::Error, false))
        );
    }

    #[test]
    fn operators() {
        assert_eq!(op_class(BinaryOp::Mod), OpClass::Remainder);
        assert_eq!(op_class(BinaryOp::Ge), OpClass::Ordering);
        assert_eq!(op_class(BinaryOp::Ne), OpClass::Equality);
        assert_eq!(op_class(BinaryOp::Or), OpClass::Logical);
        assert_eq!(op_symbol(BinaryOp::And), "&&");
        assert_eq!(op_verb(BinaryOp::Sub), "subtract");
        assert!(is_integral(&Type::Bool) && !is_integral(&Type::Double));
        assert!(is_scalar(&Type::Char) && !is_scalar(&Type::String));
        assert_eq!(arithmetic_result(&Type::Char, &Type::Char), Type::Int);
    }

    #[test]
    fn plus_joins_text_with_text_or_a_character() {
        use Type as T;
        let list = Type::lib(b2c_ir::types::LibType::Vector, vec![T::Char]).expect("type");
        for (l, r) in [(T::String, T::String), (T::String, T::Char), (T::Char, T::String)] {
            assert!(joins_text(&l, &r), "{l:?} + {r:?}");
        }
        for (l, r) in [
            (T::Char, T::Char),
            (T::String, T::Int),
            (T::Double, T::String),
            (T::String, T::Bool),
            (T::String, list.clone()),
            (list, T::String),
            (T::Int, T::Int),
            (T::Error, T::String),
        ] {
            assert!(!joins_text(&l, &r), "{l:?} + {r:?}");
        }
    }

    #[test]
    fn assignment_adds_char_to_text() {
        assert_eq!(assignment(&Type::Char, &Type::String), Conversion::Widening);
        for from in [Type::Int, Type::Double, Type::Bool, Type::Void] {
            assert_eq!(assignment(&from, &Type::String), conversion(&from, &Type::String));
        }
        assert_eq!(assignment(&Type::String, &Type::Char), Conversion::Invalid);
        assert_eq!(assignment(&Type::Double, &Type::Int), Conversion::Narrowing);
    }

    #[test]
    fn checks_accept_by_conversion_or_membership() {
        use b2c_ir::types::NoFacts;
        let gone = Type::Named(b2c_ir::ids::SymbolId::new("sym_gone").expect("id"));
        let list = Type::lib(b2c_ir::types::LibType::Vector, vec![Type::Int]).expect("type");
        let cases = [
            (TypeClass::Integer, Type::Double, Some(true)),
            (TypeClass::Integer, Type::Bool, Some(true)),
            (TypeClass::Integer, Type::String, Some(false)),
            (TypeClass::Number, Type::Char, Some(true)),
            (TypeClass::Number, list.clone(), Some(false)),
            (TypeClass::Bool, Type::Int, Some(true)),
            (TypeClass::Bool, Type::Void, Some(false)),
            (TypeClass::Any, Type::Void, Some(false)),
            (TypeClass::Any, gone.clone(), Some(true)),
            (TypeClass::Text, Type::Char, Some(true)),
            (TypeClass::Text, Type::Int, Some(false)),
            (TypeClass::Collection, list, Some(true)),
            (TypeClass::Collection, gone.clone(), None),
            (TypeClass::Number, gone, Some(false)),
            (TypeClass::Text, Type::Error, Some(true)),
            (TypeClass::Integer, Type::Error, Some(true)),
        ];
        for (class, ty, expected) in cases {
            assert_eq!(
                check_accepts(class, &ty, &NoFacts),
                expected,
                "{ty:?} in {class:?}"
            );
        }
    }

    #[test]
    fn integer_division() {
        let origin = Origin::whole(ModuleId::new("m").expect("id"), BlockId::new("b").expect("id"));
        let int = |ty: Type| Expr {
            kind: ExprKind::Int(NumLit::int(1)),
            ty,
            origin: origin.clone(),
        };
        let div = |l: Type, r: Type, op: BinaryOp| Expr {
            kind: ExprKind::Binary {
                op,
                lhs: Box::new(int(l)),
                rhs: Box::new(int(r)),
            },
            ty: Type::Int,
            origin: origin.clone(),
        };
        assert!(is_integer_division(&div(Type::Int, Type::Int, BinaryOp::Div)));
        assert!(is_integer_division(&div(Type::Char, Type::Int, BinaryOp::Div)));
        assert!(!is_integer_division(&div(Type::Double, Type::Int, BinaryOp::Div)));
        assert!(!is_integer_division(&div(Type::Int, Type::Int, BinaryOp::Mul)));
        assert!(!is_integer_division(&int(Type::Int)));
    }
}
