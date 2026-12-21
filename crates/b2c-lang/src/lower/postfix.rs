//! Lowering the postfix forms of expression slots
//! (docs/plans/m3-contracts/expr-slots.md §2.5): `v[i]` and `v.at(i)`, a
//! struct's field `p.x`, and the member functions of the closed library
//! table, `size`, `length`, `empty`, `front`, `top`, `contains` and
//! `substr`. Each becomes the node the block that writes the same C++
//! lowers to (*item of*, *letter of*, *of*, *length of*, *is empty*, *next
//! item of*, *contains*, *part of*), with that block's typing, so later
//! stages cannot tell a slot from the block.

use b2c_ir::diag::Location;
use b2c_ir::ids::SymbolId;
use b2c_ir::sast::{Expr, ExprKind, Origin, TextOp};
use b2c_ir::types::{LibType, Type, TypeClass};

use super::Lowerer;
use super::convert::Subject;
use super::expr::error_expr;
use super::typed::member_type;
use crate::codes;
use crate::messages::{a_type, quoted};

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
        if args.len() != takes {
            let values = match takes {
                0 => String::from("no values"),
                1 => String::from("1 value"),
                n => format!("{n} values"),
            };
            let given = match args.len() {
                1 => String::from("1 is"),
                n => format!("{n} are"),
            };
            let message = format!(
                "{} takes {values}, but {given} given.",
                quoted(&format!("{name}()"))
            );
            self.diags.error(codes::ARGUMENT_COUNT, at, message);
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
}
