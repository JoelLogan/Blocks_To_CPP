//! Lowering the library forms of expression slots
//! (docs/plans/m3-contracts/expr-slots.md §2.5): `v[i]` and `v.at(i)`, a
//! struct's field `p.x`, the member functions of the closed library table
//! (`size`, `length`, `empty`, `front`, `top`, `contains` and `substr`),
//! its free functions (`std::sqrt`, `std::max`, `std::to_string`, …) and
//! `static_cast` to the four basic types. Each becomes the node the block
//! that writes the same C++ lowers to (*item of*, *letter of*, *of*,
//! *length of*, *is empty*, *next item of*, *contains*, *part of*, the math
//! blocks, *as text*, *as number*, *convert*), with that block's checks, so
//! later stages cannot tell a slot from the block; and a brace list, *list
//! of*, typed by its place.

use b2c_ir::diag::Location;
use b2c_ir::ids::SymbolId;
use b2c_ir::sast::{Expr, ExprKind, MathOp, Origin, TextOp};
use b2c_ir::types::{LibType, Type, TypeClass};
use b2c_model::Token;

use super::Lowerer;
use super::convert::Subject;
use super::expr::error_expr;
use super::text::number_type;
use super::typed::member_type;
use crate::codes;
use crate::library::LibFn;
use crate::messages::{a_type, quoted, shown};

/// A part of a slot's form for its messages ("The position in `v`").
fn phrase(text: String, stores: bool) -> Subject {
    Subject::Phrase { text, stores }
}

/// The library type of a value, if it has one.
fn lib(ty: &Type) -> Option<(LibType, &[Type])> {
    match ty {
        Type::Lib(app) => Some((app.ty(), app.args())),
        _ => None,
    }
}

impl Lowerer<'_> {
    /// How a value is named in a message: a variable by its name, anything
    /// else as "this value".
    fn operand_name(&self, value: &Expr) -> String {
        match &value.kind {
            ExprKind::Var(sym) => self.name_of(sym),
            _ => String::from("this value"),
        }
    }

    /// `B2C-E0302` for a form used on a value it does not work on.
    fn wrong_operand(&mut self, value: &Expr, form: &str, needs: &str) {
        let message = format!(
            "{form} works on {needs}, but {} is {}.",
            self.operand_name(value),
            a_type(&value.ty, &self.symbols)
        );
        self.diags
            .error(codes::BAD_OPERANDS, value.origin.location(), message);
    }

    /// `object[index]` (`checked` false) or `object.at(index)` (`checked`
    /// true): *item of* on a list, deque or map, *letter of* on text (which
    /// is written `s.at(i)` either way).
    pub(super) fn slot_item(&mut self, object: Expr, index: Expr, checked: bool, origin: Origin) -> Expr {
        let form = if checked { "`at`" } else { "`[ ]`" };
        if object.ty == Type::Error {
            return error_expr(origin);
        }
        if object.ty == Type::String {
            let subject = phrase(format!("The position in {}", self.operand_name(&object)), false);
            self.check_conversion(&index, &Type::Int, &subject);
            return Expr {
                kind: ExprKind::Letter {
                    text: Box::new(object),
                    index: Box::new(index),
                },
                ty: Type::Char,
                origin,
            };
        }
        let (expects, item) = match lib(&object.ty) {
            Some((LibType::Vector | LibType::Deque, [item])) => (Type::Int, item.clone()),
            Some((LibType::Map, [key, value])) => (key.clone(), value.clone()),
            _ => {
                if object.ty.is_in(TypeClass::Indexable, &self.symbols).is_some() {
                    self.wrong_operand(&object, form, "a list, a deque, a map or text");
                }
                return error_expr(origin);
            }
        };
        let name = self.operand_name(&object);
        let subject = if expects == Type::Int {
            phrase(format!("The position in {name}"), false)
        } else {
            phrase(format!("A key of {name}"), true)
        };
        self.check_conversion(&index, &expects, &subject);
        Expr {
            kind: ExprKind::Item {
                collection: Box::new(object),
                index: Box::new(index),
                checked,
            },
            ty: item,
            origin,
        }
    }

    /// `object.field`: *of* on a struct value; a field that the struct does
    /// not have, or a value that is no struct, is `B2C-E0444`.
    pub(super) fn slot_field(
        &mut self,
        object: Expr,
        field: &SymbolId,
        at: Location,
        origin: Origin,
    ) -> Expr {
        if object.ty == Type::Error {
            return error_expr(origin);
        }
        if let Some(ty) = member_type(&self.symbols, &object.ty, field)
            && object.ty.is_in(TypeClass::Struct, &self.symbols) == Some(true)
        {
            return Expr {
                kind: ExprKind::Field {
                    object: Box::new(object),
                    field: field.clone(),
                },
                ty,
                origin,
            };
        }
        let member = self.symbols.get(field).map(|symbol| quoted(symbol.name.as_str()));
        let message = if object.ty.is_in(TypeClass::Struct, &self.symbols) == Some(true) {
            match member {
                Some(member) => format!("{} has no field {member}.", self.type_name(&object.ty)),
                // A field that was removed.
                None => format!("{} has no such field.", self.type_name(&object.ty)),
            }
        } else {
            format!(
                "{} is {}, which has no fields: only a struct value has fields after a `.`.",
                self.operand_name(&object),
                a_type(&object.ty, &self.symbols)
            )
        };
        self.diags.error(codes::NO_SUCH_FIELD, at, message);
        error_expr(origin)
    }

    /// `object.name(args)`, a member function of the library table
    /// (`crate::library::MEMBERS`); `at` is the name's token, for a wrong
    /// number of values.
    pub(super) fn slot_method(
        &mut self,
        object: Expr,
        name: &str,
        args: Vec<Expr>,
        at: Location,
        origin: Origin,
    ) -> Expr {
        let takes = crate::library::member(name).map_or(0, |(_, takes)| takes);
        if !self.check_count(&format!("{name}()"), takes, args.len(), at) {
            return error_expr(origin);
        }
        if object.ty == Type::Error {
            return error_expr(origin);
        }
        let mut args = args.into_iter();
        let (kind, ty) = match (name, lib(&object.ty)) {
            ("at", _) => {
                let index = args.next().unwrap_or_else(|| error_expr(origin.clone()));
                return self.slot_item(object, index, true, origin);
            }
            // *length of*: `static_cast<int>(c.size())` (decision EXP-7).
            ("size" | "length", _) if object.ty == Type::String => {
                (ExprKind::TextLength(Box::new(object)), Type::Int)
            }
            ("size", Some((ty, _))) if ty.is_value() => (ExprKind::Size(Box::new(object)), Type::Int),
            ("empty", Some((ty, _))) if ty.is_value() => (ExprKind::IsEmpty(Box::new(object)), Type::Bool),
            ("front", Some((LibType::Queue, [item])))
            | ("top", Some((LibType::Stack | LibType::PriorityQueue, [item]))) => {
                let item = item.clone();
                (ExprKind::Next(Box::new(object)), item)
            }
            ("contains", Some((LibType::Vector | LibType::Deque | LibType::Set | LibType::Map, items))) => {
                let key = items.first().cloned().unwrap_or(Type::Error);
                let value = args.next().unwrap_or_else(|| error_expr(origin.clone()));
                self.check_conversion(
                    &value,
                    &key,
                    &phrase(String::from("The value to look for"), false),
                );
                let list = self.operand_name(&object);
                let location = object.origin.location();
                self.check_items_comparable_at(&object.ty, &list, location);
                let kind = ExprKind::Contains {
                    collection: Box::new(object),
                    value: Box::new(value),
                };
                (kind, Type::Bool)
            }
            ("substr", _) if object.ty == Type::String => {
                let start = args.next().unwrap_or_else(|| error_expr(origin.clone()));
                let length = args.next().unwrap_or_else(|| error_expr(origin.clone()));
                self.check_conversion(
                    &start,
                    &Type::Int,
                    &phrase(String::from("The start of the part"), false),
                );
                self.check_conversion(
                    &length,
                    &Type::Int,
                    &phrase(String::from("The length of the part"), false),
                );
                let kind = ExprKind::TextCall {
                    op: TextOp::Part,
                    args: vec![object, start, length],
                };
                (kind, Type::String)
            }
            _ => {
                let needs = match name {
                    "size" => "a collection or text",
                    "length" | "substr" => "text",
                    "empty" => "a collection (for text, compare its length() with 0)",
                    "front" => "a queue (a stack or a priority queue gives its next item with top())",
                    "top" => "a stack or a priority queue (a queue gives its next item with front())",
                    _ => "a list, a deque, a set or a map",
                };
                if object.ty.is_in(TypeClass::Collection, &self.symbols).is_some() {
                    self.wrong_operand(&object, &quoted(&format!("{name}()")), needs);
                }
                return error_expr(origin);
            }
        };
        Expr { kind, ty, origin }
    }

    /// `B2C-E0306` when a call of `name` has another number of values than
    /// `takes`; whether it has as many.
    fn check_count(&mut self, name: &str, takes: usize, given: usize, at: Location) -> bool {
        if given == takes {
            return true;
        }
        let values = match takes {
            0 => String::from("no values"),
            1 => String::from("1 value"),
            n => format!("{n} values"),
        };
        let given = match given {
            1 => String::from("1 is"),
            n => format!("{n} are"),
        };
        let message = format!("{} takes {values}, but {given} given.", quoted(name));
        self.diags.error(codes::ARGUMENT_COUNT, at, message);
        false
    }

    /// A free function of the library table (`std::sqrt(x)`), as its block:
    /// each value is a number for the math functions, text for `std::stoi`
    /// and `std::stod`, and what *as text* takes for `std::to_string`.
    pub(super) fn slot_library_call(
        &mut self,
        name: &str,
        function: LibFn,
        args: Vec<Expr>,
        at: Location,
        origin: Origin,
    ) -> Expr {
        if !self.check_count(name, function.takes(), args.len(), at) {
            return error_expr(origin);
        }
        let subject = phrase(format!("The value of {}", quoted(name)), false);
        let (op, ty) = match function {
            LibFn::ToString => {
                let value = args
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| error_expr(origin.clone()));
                return self.as_text_value(value, origin);
            }
            LibFn::Stoi | LibFn::Stod => {
                let to = if function == LibFn::Stoi {
                    Type::Int
                } else {
                    Type::Double
                };
                let text = args
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| error_expr(origin.clone()));
                self.check_conversion(&text, &Type::String, &subject);
                let ty = if text.ty == Type::Error {
                    Type::Error
                } else {
                    to.clone()
                };
                let kind = ExprKind::ToNumber {
                    to,
                    text: Box::new(text),
                };
                return Expr { kind, ty, origin };
            }
            LibFn::Math(op) | LibFn::Math2(op) => (op, Type::Double),
            LibFn::MinMax(op) => (op, number_type(&args)),
            LibFn::Abs => (MathOp::Abs, number_type(&args)),
            LibFn::Clamp => (MathOp::Clamp, number_type(&args)),
        };
        for arg in &args {
            self.check_fit(arg, &Type::Double, &subject);
        }
        self.warn_decimal_values(&args, ty == Type::Double);
        Self::math_call(op, args, ty, origin)
    }

    /// `static_cast<T>(value)`: *convert* to `int`, `double`, `char` or
    /// `bool`; any other type `T` (its token at `at`) is `B2C-E0301`.
    pub(super) fn slot_cast(&mut self, ty: &Token, value: Expr, at: Location, origin: Origin) -> Expr {
        let to = match ty {
            Token::Kw(name) if name == "int" => Type::Int,
            Token::Kw(name) if name == "double" => Type::Double,
            Token::Kw(name) if name == "char" => Type::Char,
            Token::Kw(name) if name == "bool" => Type::Bool,
            Token::Kw(name) if crate::library::TYPES.contains(&name.as_str()) => {
                let message = String::from(
                    "A slot's static_cast converts to int, double, char or bool. To turn a value into text, \
                     use std::to_string(value).",
                );
                self.diags.error(codes::CONVERSION, at, message);
                return error_expr(origin);
            }
            other => {
                let named = match other {
                    Token::Ref(sym) => self.name_of(sym),
                    Token::Kw(name) | Token::Text(name) | Token::Op(name) | Token::Num(name) => {
                        format!("`{}`", shown(name))
                    }
                    Token::Str(_) | Token::Chr(_) => String::from("this"),
                };
                let message =
                    format!("A slot's static_cast converts to int, double, char or bool, not to {named}.");
                self.diags.error(codes::CONVERSION, at, message);
                return error_expr(origin);
            }
        };
        self.convert_value(to, value, origin)
    }

    /// A brace list `{a, b}` (*list of*): its type is its place's, which
    /// must be a list, a deque or a set (`B2C-E0301`); without a place it is
    /// `B2C-E0315`. Each item (already lowered with `item`, the element
    /// type, as its place) is checked against the element type.
    pub(super) fn slot_list(
        &mut self,
        items: Vec<Expr>,
        item: Option<&Type>,
        place: Option<&Type>,
        origin: Origin,
    ) -> Expr {
        let location = origin.location();
        let ty = match place {
            None => {
                self.diags.error(
                    codes::NO_PLACE_TYPE,
                    location,
                    "A list in braces takes its type from where it is, but nothing here says which type it \
                     should have. Use it where the type is known, such as the value of a 'create' block with a \
                     chosen type, or an input of a function.",
                );
                Type::Error
            }
            Some(Type::Error) => Type::Error,
            Some(place) => match (item, place.is_in(TypeClass::Listable, &self.symbols)) {
                (Some(_), Some(true)) => place.clone(),
                (_, Some(_)) => {
                    let message = format!(
                        "A list in braces makes a list, a deque or a set, but {} is needed here.",
                        a_type(place, &self.symbols)
                    );
                    self.diags.error(codes::CONVERSION, location, message);
                    Type::Error
                }
                (_, None) => Type::Error,
            },
        };
        if let (Some(item), true) = (item, ty != Type::Error) {
            let subject = phrase(String::from("An item of the list"), true);
            for value in &items {
                self.check_conversion(value, item, &subject);
            }
        }
        Expr {
            kind: ExprKind::ListOf(items),
            ty,
            origin,
        }
    }
}
