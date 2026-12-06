//! Unit tests of the forms of types.md §5.2 that no SAST node reaches before
//! W2's blocks: items by position or key, sizes, range-`for`, and user types
//! with their generated functions, all from hand-built symbols and SAST.
//! One program that uses them all is compiled with the `g++` on `PATH` and
//! every `/usr/bin/g++-N`, under C++17 and C++20 with the *strict* warnings,
//! and run; so are the every-block program and a program of three modules
//! with every row of w3-modules.md §1.7.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use b2c_ir::headers::{Header, ItemHeaders};
use b2c_ir::ids::{BlockId, ModuleId, SymbolId};
use b2c_ir::layout::Layout;
use b2c_ir::sast::{
    Block, CppStandard, Expr, ExprKind, FunctionDef, Item, ItemKind, MainDef, Module, Origin, OutputStream,
    Param, PassMode, PrintSeparator, Program, Stmt, StmtKind, Symbol, SymbolKind, SymbolTable, VarDecl,
};
use b2c_ir::text::{Ident, NumLit, NumType, StrLit};
use b2c_ir::types::{LibType, Type};

use super::{CDecl, LoweredModule, Lowerer, Placed, name_expr};
use crate::CodegenOptions;
use crate::cast::{BinOp, CBlock, CExpr, CStmt, CStmtKind, CTypeDef};
use crate::emit;

// ---- building symbols and SAST ------------------------------------------

fn origin(block: &str) -> Origin {
    Origin::whole(ModuleId::new("mod_main").unwrap(), BlockId::new(block).unwrap())
}

fn header(name: &str) -> Header {
    Header::standard(name).unwrap()
}

fn headers(names: &[&str]) -> BTreeSet<Header> {
    names.iter().map(|name| header(name)).collect()
}

fn lib(ty: LibType, args: Vec<Type>) -> Type {
    Type::lib(ty, args).unwrap()
}

fn list(of: Type) -> Type {
    lib(LibType::Vector, vec![of])
}

/// A symbol table and the SAST around it.
#[derive(Default)]
struct Sast {
    symbols: SymbolTable,
    next: u32,
}

impl Sast {
    fn id(&mut self) -> SymbolId {
        self.next += 1;
        SymbolId::new(&format!("sym_{}", self.next)).unwrap()
    }

    fn insert(&mut self, id: &SymbolId, name: &str, kind: SymbolKind, ty: Type) {
        let symbol = Symbol {
            name: Ident::new(name).unwrap(),
            kind,
            ty,
            origin: origin(&format!("blk_{}", id.as_str())),
        };
        self.symbols.symbols.insert(id.clone(), symbol);
    }

    fn add(&mut self, name: &str, kind: SymbolKind, ty: Type) -> SymbolId {
        let id = self.id();
        self.insert(&id, name, kind, ty);
        id
    }

    fn var(&mut self, name: &str, ty: Type) -> SymbolId {
        self.add(name, SymbolKind::Variable { is_const: false }, ty)
    }

    fn structure(
        &mut self,
        name: &str,
        fields: &[(&str, Type)],
        comparable: bool,
        printable: bool,
    ) -> SymbolId {
        let id = self.id();
        let fields = fields
            .iter()
            .map(|(field, ty)| self.add(field, SymbolKind::Field { owner: id.clone() }, ty.clone()))
            .collect();
        let kind = SymbolKind::Struct {
            fields,
            comparable,
            printable,
        };
        self.insert(&id, name, kind, Type::Named(id.clone()));
        id
    }

    fn enumeration(&mut self, name: &str, values: &[&str]) -> SymbolId {
        let id = self.id();
        let values = values
            .iter()
            .map(|value| {
                self.add(
                    value,
                    SymbolKind::Enumerator { owner: id.clone() },
                    Type::Named(id.clone()),
                )
            })
            .collect();
        self.insert(&id, name, SymbolKind::Enum { values }, Type::Named(id.clone()));
        id
    }

    fn ty(&self, id: &SymbolId) -> Type {
        self.symbols.get(id).unwrap().ty.clone()
    }

    fn get(&self, id: &SymbolId) -> Expr {
        expr(ExprKind::Var(id.clone()), self.ty(id))
    }

    fn program(&self, standard: CppStandard, items: Vec<Item>) -> Program {
        let modules = vec![Module {
            id: ModuleId::new("mod_main").unwrap(),
            name: String::from("main"),
            items,
        }];
        Program {
            standard,
            layout: Layout::flat(&modules, &self.symbols),
            spellings: b2c_ir::spelling::Spellings::default(),
            modules,
            symbols: self.symbols.clone(),
        }
    }
}

fn expr(kind: ExprKind, ty: Type) -> Expr {
    Expr {
        kind,
        ty,
        origin: origin("expr"),
    }
}

fn int(text: &str) -> Expr {
    expr(
        ExprKind::Int(NumLit::parse(text, NumType::Int).unwrap()),
        Type::Int,
    )
}

fn text(value: &str) -> Expr {
    expr(ExprKind::Str(StrLit::new(value).unwrap()), Type::String)
}

fn compare(op: b2c_ir::sast::BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
    expr(
        ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        Type::Bool,
    )
}

fn stmt(kind: StmtKind) -> Stmt {
    Stmt {
        kind,
        origin: origin("stmt"),
        comment: None,
    }
}

fn declare(id: &SymbolId, init: Option<Expr>) -> Stmt {
    stmt(StmtKind::VarDecl(VarDecl {
        symbol: id.clone(),
        init,
        is_const: false,
        written_auto: false,
        is_constexpr: false,
        is_static: false,
    }))
}

fn print(items: Vec<Expr>) -> Stmt {
    stmt(StmtKind::Print {
        items,
        separator: PrintSeparator::Space,
        newline: true,
        stream: OutputStream::Out,
    })
}

fn item(kind: ItemKind) -> Item {
    Item {
        kind,
        origin: origin("item"),
        comment: None,
        headers: ItemHeaders::default(),
        shared: false,
        namespace: None,
    }
}

/// A lowerer over `program` with an item started, its code in the body part.
fn body_lowerer(program: &Program) -> Lowerer<'_> {
    let mut lowerer = Lowerer::new(program);
    lowerer.start_item();
    lowerer.start_body();
    lowerer.scopes = vec![Vec::new()];
    lowerer
}

// ---- items, sizes and range-`for` ---------------------------------------

#[test]
fn positions_are_cast_to_size_but_literals_and_keys_are_not() {
    let mut sast = Sast::default();
    let numbers = sast.var("numbers", list(Type::Int));
    let letters = sast.var("letters", lib(LibType::Deque, vec![Type::Char]));
    let ages = sast.var("ages", lib(LibType::Map, vec![Type::String, Type::Int]));
    let word = sast.var("word", Type::String);
    let i = sast.var("i", Type::Int);
    let c = sast.var("c", Type::Char);
    let program = sast.program(CppStandard::Cpp20, Vec::new());

    let mut lowerer = body_lowerer(&program);
    let at = lowerer.element_at(&sast.get(&numbers), &sast.get(&i));
    assert_eq!(emit::expr_text(&at), "numbers.at(static_cast<std::size_t>(i))\n");
    assert_eq!(lowerer.item_headers.body, headers(&["<cstddef>", "<vector>"]));
    assert!(lowerer.item_headers.decl.is_empty());

    let mut lowerer = body_lowerer(&program);
    let at = lowerer.element_at(&sast.get(&numbers), &int("2"));
    assert_eq!(emit::expr_text(&at), "numbers.at(2)\n");
    assert_eq!(
        lowerer.item_headers.body,
        headers(&["<vector>"]),
        "no cast, no <cstddef>"
    );

    let mut lowerer = body_lowerer(&program);
    let cases = [
        (
            sast.get(&letters),
            sast.get(&c),
            "letters.at(static_cast<std::size_t>(c))",
        ),
        (sast.get(&ages), sast.get(&word), "ages.at(word)"),
        (sast.get(&ages), text("Ann"), "ages.at(\"Ann\")"),
        (
            sast.get(&word),
            sast.get(&i),
            "word.at(static_cast<std::size_t>(i))",
        ),
        (text("abc"), int("0"), "std::string(\"abc\").at(0)"),
    ];
    for (container, index, expected) in cases {
        let at = lowerer.element_at(&container, &index);
        assert_eq!(emit::expr_text(&at).trim_end(), expected);
    }
    assert_eq!(
        lowerer.item_headers.body,
        headers(&["<cstddef>", "<deque>", "<map>", "<string>"])
    );
}

#[test]
fn sizes_are_ints() {
    let mut sast = Sast::default();
    let ids = sast.var("ids", lib(LibType::Set, vec![Type::Int]));
    let program = sast.program(CppStandard::Cpp20, Vec::new());
    let mut lowerer = body_lowerer(&program);
    let size = lowerer.size_of(&sast.get(&ids));
    assert_eq!(emit::expr_text(&size), "static_cast<int>(ids.size())\n");
    let size = lowerer.size_of(&text("abc"));
    assert_eq!(
        emit::expr_text(&size),
        "static_cast<int>(std::string(\"abc\").size())\n"
    );
    assert_eq!(lowerer.item_headers.body, headers(&["<set>", "<string>"]));
}

#[test]
fn range_for_binds_an_item_or_a_key_and_a_value() {
    let mut sast = Sast::default();
    let numbers = sast.var("numbers", list(Type::Int));
    let ages = sast.var("ages", lib(LibType::Map, vec![Type::String, Type::Int]));
    let n = sast.var("n", Type::Int);
    let name = sast.var("name", Type::String);
    let age = sast.var("age", Type::Int);
    let program = sast.program(CppStandard::Cpp17, Vec::new());
    let mut lowerer = body_lowerer(&program);

    let body = Block {
        stmts: vec![print(vec![sast.get(&n)])],
    };
    let one = lowerer.range_for(std::slice::from_ref(&n), &sast.get(&numbers), &body);
    assert_eq!(
        emit::stmt_text(&one),
        "for (const auto& n : numbers) {\n    std::cout << n << '\\n';\n}\n"
    );
    let body = Block {
        stmts: vec![print(vec![sast.get(&name), sast.get(&age)])],
    };
    let pair = lowerer.range_for(&[name.clone(), age.clone()], &sast.get(&ages), &body);
    assert_eq!(
        emit::stmt_text(&pair),
        "for (const auto& [name, age] : ages) {\n    std::cout << name << \" \" << age << '\\n';\n}\n"
    );
    assert_eq!(
        lowerer.item_headers.body,
        headers(&["<iostream>", "<map>", "<string>", "<vector>"])
    );
    // The loop variables are visible in the body only.
    assert!(lowerer.scopes.iter().flatten().all(|ident| ident.as_str() != "n"));

    // One or two variables, each a variable symbol; anything else is an
    // error placeholder.
    let missing = SymbolId::new("sym_missing").unwrap();
    for vars in [
        Vec::new(),
        vec![n.clone(), name.clone(), age.clone()],
        vec![missing],
    ] {
        let kind = lowerer.range_for(&vars, &sast.get(&numbers), &Block::default());
        assert_eq!(emit::stmt_text(&kind), "/* error */;\n", "{vars:?}");
    }
}

// ---- structs and enums ----------------------------------------------------

/// A struct `Point { int x; std::vector<std::string> tags; }` and its
/// definition under `standard`, with the headers it recorded.
fn point(standard: CppStandard, comparable: bool, printable: bool) -> (String, ItemHeaders) {
    let mut sast = Sast::default();
    let fields = [("x", Type::Int), ("tags", list(Type::String))];
    let point = sast.structure("Point", &fields, comparable, printable);
    let program = sast.program(standard, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    let def = lowerer.struct_def(&point, &BTreeMap::new()).unwrap();
    (
        emit::type_def_text(&CTypeDef::Struct(def)),
        std::mem::take(&mut lowerer.item_headers),
    )
}

#[test]
fn comparable_structs_default_the_spaceship_in_cpp20() {
    let (text, headers) = point(CppStandard::Cpp20, true, false);
    assert_eq!(
        text,
        "struct Point {
    int x{};
    std::vector<std::string> tags{};

    auto operator<=>(const Point&) const = default;
};
"
    );
    assert_eq!(
        headers.decl,
        self::headers(&["<compare>", "<string>", "<vector>"])
    );
    assert!(headers.body.is_empty(), "a type's definition is its declaration");
    for standard in [CppStandard::Cpp23, CppStandard::Cpp26] {
        assert_eq!(point(standard, true, false).0, text);
    }
}

#[test]
fn comparable_structs_get_six_hidden_friends_in_cpp17() {
    let (text, headers) = point(CppStandard::Cpp17, true, false);
    let mut expected = String::from("struct Point {\n    int x{};\n    std::vector<std::string> tags{};\n");
    for op in ["==", "!=", "<", ">", "<=", ">="] {
        write!(
            expected,
            "\n    friend bool operator{op}(const Point& lhs, const Point& rhs) {{
        return std::tie(lhs.x, lhs.tags) {op} std::tie(rhs.x, rhs.tags);
    }}\n"
        )
        .unwrap();
    }
    expected.push_str("};\n");
    assert_eq!(text, expected);
    assert_eq!(headers.decl, self::headers(&["<string>", "<tuple>", "<vector>"]));
}

#[test]
fn printable_structs_get_a_hidden_friend_operator() {
    let mut sast = Sast::default();
    let color = sast.enumeration("Color", &["Red"]);
    let fields = [
        ("name", Type::String),
        ("passed", Type::Bool),
        ("color", Type::Named(color)),
    ];
    let student = sast.structure("Student", &fields, false, true);
    let program = sast.program(CppStandard::Cpp20, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    let def = lowerer.struct_def(&student, &BTreeMap::new()).unwrap();
    assert_eq!(
        emit::type_def_text(&CTypeDef::Struct(def)),
        "struct Student {
    std::string name{};
    bool passed{};
    Color color{};

    friend std::ostream& operator<<(std::ostream& out, const Student& value) {
        out << \"Student{name: \" << value.name << \", passed: \" << (value.passed ? \"true\" : \"false\")
            << \", color: \" << value.color << \"}\";
        return out;
    }
};
"
    );
    assert_eq!(lowerer.item_headers.decl, headers(&["<ostream>", "<string>"]));
    assert_eq!(
        point(CppStandard::Cpp17, false, false).1.decl,
        headers(&["<string>", "<vector>"])
    );
}

#[test]
fn generated_parameters_avoid_every_name_in_the_program() {
    let mut sast = Sast::default();
    let fields = [
        ("lhs", Type::Int),
        ("rhs", Type::Int),
        ("out", Type::Int),
        ("value", Type::Int),
    ];
    let clash = sast.structure("Clash", &fields, true, true);
    sast.var("lhs2", Type::Int);
    let program = sast.program(CppStandard::Cpp17, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    let def = lowerer.struct_def(&clash, &BTreeMap::new()).unwrap();
    let text = emit::type_def_text(&CTypeDef::Struct(def));
    assert!(
        text.contains("friend bool operator==(const Clash& lhs3, const Clash& rhs2)"),
        "{text}"
    );
    assert!(
        text.contains("std::tie(lhs3.lhs, lhs3.rhs, lhs3.out, lhs3.value)"),
        "{text}"
    );
    assert!(
        text.contains("operator<<(std::ostream& out2, const Clash& value2)"),
        "{text}"
    );
}

#[test]
fn structs_without_fields_leave_parameters_unnamed() {
    let mut sast = Sast::default();
    let empty = sast.structure("Empty", &[], true, true);
    let program = sast.program(CppStandard::Cpp17, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    let def = lowerer.struct_def(&empty, &BTreeMap::new()).unwrap();
    let text = emit::type_def_text(&CTypeDef::Struct(def));
    assert!(
        text.starts_with(
            "struct Empty {\n    friend bool operator==(const Empty&, const Empty&) {\n        return true;\n    }\n\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("friend bool operator<(const Empty&, const Empty&) {\n        return false;\n    }"),
        "{text}"
    );
    assert!(
        text.contains("friend bool operator>=(const Empty&, const Empty&) {\n        return true;\n    }"),
        "{text}"
    );
    assert!(
        text.ends_with(
            "    friend std::ostream& operator<<(std::ostream& out, const Empty&) {
        out << \"Empty{}\";
        return out;
    }
};
"
        ),
        "{text}"
    );
    assert_eq!(
        lowerer.item_headers.decl,
        headers(&["<ostream>"]),
        "no std::tie, no <tuple>"
    );
}

#[test]
fn enums_get_print_support_where_they_are_printed_or_joined() {
    let mut sast = Sast::default();
    let color = sast.enumeration("Color", &["Red", "Green"]);
    let program = sast.program(CppStandard::Cpp20, Vec::new());

    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    let def = lowerer.enum_def(&color, false, false).unwrap();
    assert_eq!(
        emit::type_def_text(&CTypeDef::Enum(def)),
        "enum class Color { Red, Green };\n"
    );
    assert!(lowerer.item_headers.decl.is_empty());

    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    let def = lowerer.enum_def(&color, true, true).unwrap();
    assert_eq!(
        emit::type_def_text(&CTypeDef::Enum(def)),
        "enum class Color { Red, Green };

std::ostream& operator<<(std::ostream& out, Color value) {
    switch (value) {
        case Color::Red:
            return out << \"Red\";
        case Color::Green:
            return out << \"Green\";
    }
    return out;
}

namespace b2c {

inline std::string to_text(Color value) {
    switch (value) {
        case Color::Red:
            return \"Red\";
        case Color::Green:
            return \"Green\";
    }
    return \"\";
}

}  // namespace b2c
"
    );
    assert_eq!(lowerer.item_headers.decl, headers(&["<ostream>", "<string>"]));

    let none = sast.enumeration("None", &[]);
    let program = sast.program(CppStandard::Cpp20, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    let def = lowerer.enum_def(&none, true, true).unwrap();
    assert_eq!(
        emit::type_def_text(&CTypeDef::Enum(def)),
        "enum class None {};

std::ostream& operator<<(std::ostream& out, None) {
    return out;
}

namespace b2c {

inline std::string to_text(None) {
    return \"\";
}

}  // namespace b2c
"
    );
}

#[test]
fn only_structs_and_enums_have_definitions() {
    let mut sast = Sast::default();
    let color = sast.enumeration("Color", &["Red"]);
    let point = sast.structure("Point", &[], false, false);
    let n = sast.var("n", Type::Int);
    let missing = SymbolId::new("sym_missing").unwrap();
    let program = sast.program(CppStandard::Cpp20, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    assert!(lowerer.struct_def(&color, &BTreeMap::new()).is_none());
    assert!(lowerer.struct_def(&n, &BTreeMap::new()).is_none());
    assert!(lowerer.struct_def(&missing, &BTreeMap::new()).is_none());
    assert!(lowerer.enum_def(&point, true, true).is_none());
    assert!(lowerer.enum_def(&missing, true, true).is_none());
}

// ---- headers per item part -----------------------------------------------

#[test]
fn headers_are_recorded_per_item_part_and_reach_the_cpp() {
    let program = Sast::default().program(CppStandard::Cpp20, Vec::new());
    let mut lowerer = Lowerer::new(&program);
    lowerer.start_item();
    lowerer.include("<vector>");
    lowerer.start_body();
    lowerer.include("<map>");
    assert_eq!(lowerer.item_headers.decl, headers(&["<vector>"]));
    assert_eq!(lowerer.item_headers.body, headers(&["<map>"]));
    let catalog = ItemHeaders {
        decl: headers(&["<cmath>"]),
        body: headers(&["<algorithm>"]),
    };
    lowerer.finish_item(&catalog);
    assert!(lowerer.item_headers.is_empty());
    assert_eq!(
        lowerer.usage.includes,
        headers(&["<algorithm>", "<cmath>", "<map>", "<vector>"])
    );
}

#[test]
fn every_header_the_generator_names_is_standard() {
    let named = [
        "<string>",
        "<cstddef>",
        "<cstdlib>",
        "<iostream>",
        "<limits>",
        "<compare>",
        "<tuple>",
        "<ostream>",
    ];
    let helpers = crate::helpers::Helper::ALL
        .iter()
        .flat_map(|helper| helper.headers());
    for name in named.iter().chain(helpers) {
        assert!(Header::standard(name).is_some(), "{name}");
    }
}

// ---- the whole program, compiled and run --------------------------------

/// What [`forms_program`] prints.
const FORMS_OUTPUT: &str = "true false false false true true
true false false false true true
Student{name: , mark: 0, color: Red, passed: false, average: 0}
Red Empty{}
colour: Red
5 7
c
Ann 30
5
7
0 1
Student{name: , mark: 0, color: Red, passed: false, average: 0}
Red
1 2 1
";

/// `std::cout << items… << '\n';`
fn cout(lowerer: &mut Lowerer<'_>, items: Vec<CExpr>) -> CStmt {
    lowerer.include("<iostream>");
    let mut chain = CExpr::fixed("std::cout");
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            chain = CExpr::binary(BinOp::Shl, chain, CExpr::fixed("' '"));
        }
        chain = CExpr::binary(BinOp::Shl, chain, item);
    }
    CStmt::new(CStmtKind::Expr(CExpr::binary(
        BinOp::Shl,
        chain,
        CExpr::fixed("'\\n'"),
    )))
}

/// `object.name(args…);`
fn call(object: &Ident, name: &'static str, args: Vec<CExpr>) -> CStmt {
    CStmt::new(CStmtKind::Expr(CExpr::method(
        name_expr(object.clone()),
        name,
        args,
    )))
}

/// Inserts statements before a body's last statement (`main`'s `return 0;`)
/// or at its end.
fn splice(body: &mut CBlock, stmts: Vec<CStmt>, before_last: bool) {
    let at = if before_last {
        body.stmts.len().saturating_sub(1)
    } else {
        body.stmts.len()
    };
    body.stmts.splice(at..at, stmts);
}

/// A program with every M3 sample value type, a comparable struct used with
/// all six comparisons and as the key of a `std::set` and a `std::map`, a
/// printable struct, an enum printed and joined, indexed access, a size
/// compared with an `int`, range-`for` loops and read-only parameters of
/// library and user types (types.md §9). It prints [`FORMS_OUTPUT`].
#[allow(clippy::too_many_lines, clippy::many_single_char_names)] // names as in the C++
fn forms_program(standard: CppStandard) -> String {
    use b2c_ir::sast::BinaryOp as Op;
    let mut sast = Sast::default();
    let color = sast.enumeration("Color", &["Red", "Green", "Blue"]);
    let named_color = Type::Named(color.clone());
    let map = |k: Type, v: Type| lib(LibType::Map, vec![k, v]);
    let point_fields = [
        ("x", Type::Int),
        ("y", Type::Double),
        ("name", Type::String),
        ("list", list(Type::Int)),
        ("tags", lib(LibType::Set, vec![Type::String])),
        ("counts", map(Type::String, Type::Int)),
        ("pending", lib(LibType::Queue, vec![Type::Int])),
        ("undo", lib(LibType::Stack, vec![Type::String])),
        ("letters", lib(LibType::Deque, vec![Type::Char])),
        ("grid", list(list(Type::Int))),
        ("color", named_color.clone()),
        ("flag", Type::Bool),
        ("grade", Type::Char),
    ];
    let point = sast.structure("Point", &point_fields, true, false);
    let student_fields = [
        ("name", Type::String),
        ("mark", Type::Int),
        ("color", named_color.clone()),
        ("passed", Type::Bool),
        ("average", Type::Double),
    ];
    let student = sast.structure("Student", &student_fields, true, true);
    let empty = sast.structure("Empty", &[], true, true);
    let point_ty = Type::Named(point.clone());

    // Variables of every sample value type (`b2c_ir::types::sample_types`),
    // with the comparable struct as `Point` and the enum as `Color`.
    let numbers = sast.var("numbers", list(Type::Int));
    let values = [
        sast.var("averages", list(Type::Double)),
        sast.var("shapes", list(point_ty.clone())),
        sast.var("grid", list(list(Type::Int))),
        sast.var("letters", lib(LibType::Deque, vec![Type::Char])),
        sast.var("ids", lib(LibType::Set, vec![Type::Int])),
        sast.var("words", lib(LibType::Set, vec![Type::String])),
        sast.var("readings", map(Type::Int, list(Type::Double))),
        sast.var("waiting", lib(LibType::Queue, vec![Type::Int])),
        sast.var("history", lib(LibType::Stack, vec![Type::String])),
        sast.var("best", lib(LibType::PriorityQueue, vec![Type::Double])),
        sast.var("lines", list(Type::String)),
        sast.var("people", list(Type::Named(student.clone()))),
    ];
    let ages = sast.var("ages", map(Type::String, Type::Int));
    let points = sast.var("points", lib(LibType::Set, vec![point_ty.clone()]));
    let scores = sast.var("scores", map(point_ty.clone(), Type::Int));
    let p = sast.var("p", point_ty.clone());
    let q = sast.var("q", point_ty);
    let s = sast.var("s", Type::Named(student.clone()));
    let c = sast.var("c", named_color.clone());
    let e = sast.var("e", Type::Named(empty.clone()));
    let f = sast.var("f", Type::Named(empty.clone()));
    let i = sast.var("i", Type::Int);
    // A variable named `to_string`, as W1 named the enum's text function: the
    // join below calls `b2c::to_text(c)`, which no user name can hide.
    let hiding = sast.var("to_string", Type::Int);
    let label = sast.var("label", Type::String);
    let name = sast.var("name", Type::String);
    let age = sast.var("age", Type::Int);
    let n = sast.var("n", Type::Int);

    // void show(const std::set<Point>& points, const Student& student,
    //           Color color, std::vector<int>& numbers,
    //           std::map<std::string, int> copy)
    let params = [
        ("points", sast.ty(&points), PassMode::ReadOnly),
        ("student", Type::Named(student.clone()), PassMode::ReadOnly),
        ("color", named_color, PassMode::ReadOnly),
        ("numbers", list(Type::Int), PassMode::Editable),
        ("copy", sast.ty(&ages), PassMode::Copy),
    ];
    let param_ids: Vec<SymbolId> = params
        .iter()
        .map(|(name, ty, mode)| sast.add(name, SymbolKind::Parameter { mode: *mode }, ty.clone()))
        .collect();
    let show = sast.add(
        "show",
        SymbolKind::Function {
            params: param_ids.clone(),
            optional: 0,
        },
        Type::Void,
    );
    let show_def = FunctionDef {
        symbol: show.clone(),
        params: param_ids
            .iter()
            .zip(&params)
            .map(|(id, (_, _, mode))| Param {
                symbol: id.clone(),
                mode: *mode,
                origin: origin("param"),
                default: None,
            })
            .collect(),
        ret: Type::Void,
        body: Block {
            stmts: vec![
                print(vec![sast.get(&param_ids[1])]),
                print(vec![sast.get(&param_ids[2])]),
            ],
        },
    };

    let mut main_body: Vec<Stmt> = [numbers.clone()]
        .iter()
        .chain(&values)
        .chain([&ages, &points, &scores, &p, &q, &s, &c, &e, &f])
        .map(|id| declare(id, None))
        .collect();
    main_body.push(declare(&hiding, Some(int("0"))));
    main_body.push(declare(&i, Some(sast.get(&hiding))));
    main_body.push(declare(&label, None));
    for (lhs, rhs) in [(&p, &q), (&e, &f)] {
        let comparisons = [Op::Eq, Op::Ne, Op::Lt, Op::Gt, Op::Le, Op::Ge]
            .into_iter()
            .map(|op| compare(op, sast.get(lhs), sast.get(rhs)))
            .collect();
        main_body.push(print(comparisons));
    }
    main_body.push(print(vec![sast.get(&s)]));
    main_body.push(print(vec![sast.get(&c), sast.get(&e)]));
    let joined = expr(ExprKind::Join(vec![text("colour: "), sast.get(&c)]), Type::String);
    main_body.push(stmt(StmtKind::Assign {
        target: label.clone(),
        value: joined,
    }));
    main_body.push(print(vec![sast.get(&label)]));
    let main_item = item(ItemKind::Main(MainDef {
        body: Block { stmts: main_body },
        args: None,
    }));
    let show_item = item(ItemKind::Function(show_def.clone()));
    let program = sast.program(standard, vec![main_item.clone(), show_item.clone()]);
    let ident = |id: &SymbolId| program.symbols.get(id).unwrap().name.clone();

    let mut lowerer = Lowerer::new(&program);
    let mut types = Vec::new();
    lowerer.start_item();
    types.push(CTypeDef::Enum(lowerer.enum_def(&color, true, true).unwrap()));
    for def in [&point, &student, &empty] {
        types.push(CTypeDef::Struct(
            lowerer.struct_def(def, &BTreeMap::new()).unwrap(),
        ));
    }
    lowerer.finish_item(&ItemHeaders::default());

    let ItemKind::Main(main_def) = &main_item.kind else {
        unreachable!()
    };
    let mut main = lowerer.main(main_def, &main_item);
    let mut show_fn = lowerer.function(&show_def, &show_item).unwrap();

    // The forms no SAST node reaches yet, spliced into the bodies.
    lowerer.start_item();
    lowerer.start_body();
    lowerer.scopes = vec![Vec::new()];
    let size_vs_i = CExpr::binary(
        BinOp::Gt,
        lowerer.size_of(&sast.get(&numbers)),
        name_expr(ident(&i)),
    );
    let first_two = vec![
        lowerer.element_at(&sast.get(&numbers), &sast.get(&i)),
        lowerer.element_at(&sast.get(&numbers), &int("1")),
    ];
    let shown = cout(&mut lowerer, first_two);
    let first_letter = vec![lowerer.element_at(&sast.get(&label), &sast.get(&i))];
    let ages_loop = lowerer.range_for(
        &[name.clone(), age.clone()],
        &sast.get(&ages),
        &Block {
            stmts: vec![print(vec![sast.get(&name), sast.get(&age)])],
        },
    );
    let numbers_loop = lowerer.range_for(
        std::slice::from_ref(&n),
        &sast.get(&numbers),
        &Block {
            stmts: vec![print(vec![sast.get(&n)])],
        },
    );
    let found = vec![
        CExpr::method(name_expr(ident(&scores)), "count", vec![name_expr(ident(&q))]),
        lowerer.size_of(&sast.get(&points)),
    ];
    let mut extra = vec![
        call(&ident(&numbers), "push_back", vec![CExpr::fixed("5")]),
        call(&ident(&numbers), "push_back", vec![CExpr::fixed("7")]),
        call(&ident(&points), "insert", vec![name_expr(ident(&p))]),
        call(
            &ident(&ages),
            "emplace",
            vec![CExpr::fixed("\"Ann\""), CExpr::fixed("30")],
        ),
        CStmt::new(CStmtKind::If {
            branches: vec![(size_vs_i, CBlock { stmts: vec![shown] })],
            else_body: None,
        }),
    ];
    extra.push(cout(&mut lowerer, first_letter));
    extra.push(CStmt::new(ages_loop));
    extra.push(CStmt::new(numbers_loop));
    extra.push(cout(&mut lowerer, found));
    let show_call = expr(
        ExprKind::Call {
            function: show.clone(),
            args: [&points, &s, &c, &numbers, &ages].map(|id| sast.get(id)).to_vec(),
        },
        Type::Void,
    );
    extra.push(lowerer.stmt(&stmt(StmtKind::Eval { expr: show_call })));
    let sizes = [&param_ids[0], &param_ids[3], &param_ids[4]].map(|id| lowerer.size_of(&sast.get(id)));
    let sizes = cout(&mut lowerer, sizes.to_vec());
    lowerer.finish_item(&ItemHeaders::default());
    splice(&mut main.body, extra, true);
    splice(&mut show_fn.body, vec![sizes], false);

    let mut decls: Vec<Placed<CDecl>> = types
        .into_iter()
        .map(|def| Placed::global(CDecl::Type(def)))
        .collect();
    decls.push(Placed::global(CDecl::Function(0)));
    let module = LoweredModule {
        decls,
        functions: vec![Placed::global(show_fn)],
        mains: vec![main],
        usage: lowerer.usage,
        decl_parts: std::collections::BTreeMap::new(),
    };
    let options = CodegenOptions {
        project_name: String::from("Forms"),
        app_version: String::from("1.0.0"),
        ..CodegenOptions::default()
    };
    let source = emit::source_file(&module, &emit::FilePlan::single_module("main"), &options);
    assert_eq!(source.placeholders, 0, "{}", source.contents);
    source.contents
}

#[test]
fn the_forms_program_prints_as_expected() {
    insta::assert_snapshot!("forms_cpp20", forms_program(CppStandard::Cpp20));
    insta::assert_snapshot!("forms_cpp17", forms_program(CppStandard::Cpp17));
}

/// Warning flags of the *strict* level (spec §7.4.2) with `-Werror`.
pub(super) const STRICT: &[&str] = &[
    "-Wall",
    "-Wextra",
    "-Wpedantic",
    "-Werror",
    "-Wshadow",
    "-Wconversion",
    "-Wsign-conversion",
    "-Wold-style-cast",
    "-Wnon-virtual-dtor",
    "-Woverloaded-virtual",
    "-Wnull-dereference",
    "-Wdouble-promotion",
    "-Wformat=2",
    "-Wimplicit-fallthrough",
];

/// A command for g++ or a built test program. Production code spawns
/// processes only through b2c-process; this test drives g++ directly.
#[allow(clippy::disallowed_methods)]
pub(super) fn command(program: &Path) -> std::process::Command {
    std::process::Command::new(program)
}

/// The oldest GCC Blocks2Cpp supports: `b2c_toolchain::probe::MIN_GCC_MAJOR`,
/// which this crate cannot depend on (02 §2.3). C++20 forms such as
/// `operator<=>` need it: g++ 10 refuses some of them, and CI's GCC 11
/// container has a `g++-10` beside its `g++-11`.
const MIN_GCC_MAJOR: u32 = 11;

/// The compilers to check with: the `g++` on `PATH` first, then every
/// `/usr/bin/g++-N` from [`MIN_GCC_MAJOR`] on (side-by-side GCC versions,
/// 07 §7.2). Without a `g++` on `PATH` the check is skipped, unless
/// `B2C_REQUIRE_GXX` is set.
pub(super) fn compilers() -> Vec<PathBuf> {
    let path_gxx = PathBuf::from("g++");
    let works = |gxx: &Path| {
        command(gxx)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    };
    if !works(&path_gxx) {
        assert!(
            std::env::var_os("B2C_REQUIRE_GXX").is_none(),
            "B2C_REQUIRE_GXX is set but g++ was not found on PATH"
        );
        return Vec::new();
    }
    let mut found = vec![path_gxx];
    for major in MIN_GCC_MAJOR..=20 {
        let versioned = PathBuf::from(format!("/usr/bin/g++-{major}"));
        if versioned.exists() && works(&versioned) {
            found.push(versioned);
        }
    }
    found
}

#[test]
fn the_forms_program_compiles_clean_and_runs_on_every_gxx() {
    let compilers = compilers();
    if compilers.is_empty() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    for (standard, flag) in [
        (CppStandard::Cpp17, "-std=c++17"),
        (CppStandard::Cpp20, "-std=c++20"),
    ] {
        let source = forms_program(standard);
        let path = dir.path().join("forms.cpp");
        std::fs::write(&path, &source).unwrap();
        for gxx in &compilers {
            let output = command(gxx)
                .arg(flag)
                .args(STRICT)
                .arg("-fsyntax-only")
                .arg(&path)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{} {flag} rejected the program:\n{}\n--- source ---\n{source}",
                gxx.display(),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        // Built and run with the g++ on PATH: the generated operators work.
        let program = dir.path().join("forms");
        let output = command(&compilers[0])
            .arg(flag)
            .args(STRICT)
            .arg(&path)
            .arg("-o")
            .arg(&program)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let run = command(&program).output().unwrap();
        assert!(run.status.success());
        let stdout = String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n");
        assert_eq!(stdout, FORMS_OUTPUT, "{flag}");
    }
    // Every block of the catalog, W2's among them, from a project file
    // (w2.md §5.3), built and run with each compiler.
    every_block_program_compiles_clean_and_runs(&compilers, dir.path());
    // A program of three modules with every row of w3-modules.md §1.7
    // (§4.2), each header alone and the program built and run.
    super::w3_tests::every_row_program_compiles_clean_and_runs(&compilers, &dir.path().join("modules"));
}

// ---- every block of the catalog, from a project file ----------------------------------

/// The project of [`every_block_program`]: one module that uses every block
/// of the core catalog, W2's among them (w2.md §5.3): collections, text,
/// input and output, math, errors, structs and enums, control (a switch on
/// an int with *go on into the next case*, on a character and on an enum;
/// *do … then repeat*), files, functions with default values and overloads,
/// globals and constants, *add to the end*, *flip* and the bitwise changes,
/// *with arguments*, *use header* and *check at compile time*, and W3's
/// *namespace* (the function `shapes::half` in its mouth, which `main`
/// calls) and *use namespace* `std` (w3-modules.md §2.12), so the program
/// writes `using namespace std;` after its helpers and the standard names
/// short after it, and *use namespace … here* `std::this_thread` in the
/// *forever* loop's body (R9a, W3's package S), so its *wait* is written
/// `sleep_for(chrono::duration<double>(0.0))`. It is a C++20 project; the C++17 program is the same
/// project with its standard changed.
const EVERY_BLOCK_PROJECT: &str = "tests/fixtures/every_block.b2c";

/// What the every-block program prints, given [`EVERY_BLOCK_INPUT`].
const EVERY_BLOCK_OUTPUT: &str = "arguments: true
Age: Name: age 7, name Ann Lee
3 10 4.00 1024.00 3 42 7.00
random true
HELLO WORLD! 12 H World HeLLo WorLd!
true true false 42 41 2.50
joined-text
piece a
piece b
piece c
done yes
number 90
number 20
number 10
90 3 true false
Ann is 30
ids 1
next 5
then 6
Point{x: 1, y: 2, label: A, color: Green} 3 true
seven
seven or eight
starts with A
green
odd 1
odd 3
k 5 counter 2
bits 2
6 12 6.75
caught boom
inner bad
outer bad
exists true
log: added
read: first 1
half 4
format Ann Lee|  7|3.14|ff| true  |
";

/// What the every-block program reads: an age, then a name.
const EVERY_BLOCK_INPUT: &str = "7\nAnn Lee\n";

/// Every block type of a block and the blocks in it.
fn block_types(block: &b2c_model::Block, found: &mut BTreeSet<String>) {
    found.insert(block.block_type.clone());
    for input in block.inputs.values() {
        if let b2c_model::Input::Block(nested) = input {
            block_types(&nested.block, found);
        }
    }
    for child in block.statements.values().flatten().chain(&block.stack) {
        block_types(child, found);
    }
}

/// Whether a block, or a block in it, needs a toolchain capability for
/// some standard (the catalog's `requires`: *format … with*'s
/// `std::format` under C++20).
fn needs_capability(block: &b2c_model::Block) -> bool {
    let mut types = BTreeSet::new();
    block_types(block, &mut types);
    let catalog = b2c_catalog::core_catalog();
    types.iter().any(|id| {
        catalog.blocks[id]
            .requires
            .as_ref()
            .is_some_and(|requires| requires.capability.is_some())
    })
}

/// The C++ of [`EVERY_BLOCK_PROJECT`] for `standard`, through the stages a
/// build runs (load, resolve, analyse, generate), none of which may report
/// anything; with `capable` false, without `main`'s statements that hold a
/// block needing a toolchain capability (for a g++ without `std::format`
/// under C++20).
fn every_block_program(standard: CppStandard, capable: bool) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(EVERY_BLOCK_PROJECT);
    let mut document = b2c_model::load(&std::fs::read(&path).unwrap()).unwrap();
    document.project.language.standard = standard;
    if !capable {
        for block in &mut document.modules[0].workspace.blocks {
            if block.block_type == "program.main" {
                for body in block.statements.values_mut() {
                    body.retain(|statement| !needs_capability(statement));
                }
            }
        }
    }
    let catalog = b2c_catalog::core_catalog();
    let resolved = b2c_catalog::resolve_report(&document, catalog);
    assert!(resolved.diagnostics.is_empty(), "{:#?}", resolved.diagnostics);
    let analysis = b2c_lang::analyze_checked_with(
        &resolved.document,
        &resolved.diagnostics,
        &resolved.unchecked,
        catalog.sigs(),
    );
    assert!(analysis.diagnostics.is_empty(), "{:#?}", analysis.diagnostics);
    let options = CodegenOptions {
        project_name: String::from("Every Block"),
        app_version: String::from("1.0.0"),
        ..CodegenOptions::default()
    };
    let generation = crate::generate_with_report(&analysis.program, &options);
    assert_eq!(generation.placeholders, 0);
    let [file] = generation.project.files.as_slice() else {
        panic!(
            "{:?}",
            generation
                .project
                .files
                .iter()
                .map(|f| &f.path)
                .collect::<Vec<_>>()
        );
    };
    file.contents.clone()
}

#[test]
fn the_every_block_project_uses_every_block_of_the_catalog() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(EVERY_BLOCK_PROJECT);
    let document = b2c_model::load(&std::fs::read(&path).unwrap()).unwrap();
    let mut used = BTreeSet::new();
    for block in document
        .modules
        .iter()
        .flat_map(|module| &module.workspace.blocks)
    {
        block_types(block, &mut used);
    }
    // A block that needs a newer standard or a toolchain capability with no
    // older form (the catalog's `requires`, w4-editor-tools.md §6.1) cannot
    // be in a program every g++ builds under C++17; none does now (*format
    // … with* has a C++17 form, 03 §3.7.4).
    let missing: Vec<&String> = b2c_catalog::core_catalog()
        .blocks
        .iter()
        .filter(|(id, def)| {
            let needs_more = def.requires.as_ref().is_some_and(b2c_catalog::Requires::refuses);
            !used.contains(*id) && !needs_more
        })
        .map(|(id, _)| id)
        .collect();
    assert!(
        missing.is_empty(),
        "{EVERY_BLOCK_PROJECT} does not use {missing:?}"
    );
}

/// The every-block program compiles at the strict level with `-Werror`
/// under C++17 and C++20 with each of `compilers`, and each build runs (in a
/// folder of its own under `dir`, for the files it writes) and prints
/// [`EVERY_BLOCK_OUTPUT`]. Under C++20 a g++ without `std::format` (GCC 11
/// and 12) builds the program without *format … with*'s statement, and
/// prints the rest.
fn every_block_program_compiles_clean_and_runs(compilers: &[PathBuf], dir: &Path) {
    use std::io::Write as _;
    for (standard, flag) in [
        (CppStandard::Cpp17, "-std=c++17"),
        (CppStandard::Cpp20, "-std=c++20"),
    ] {
        let source = every_block_program(standard, true);
        let without = every_block_program(standard, false);
        assert_ne!(source, without);
        let expected_without: String = EVERY_BLOCK_OUTPUT
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("format "))
            .collect();
        // The *use namespace* block's directive after the helpers, the
        // namespace and the call from outside it (w3-modules.md §2.12).
        for needle in [
            "// ---- End of Blocks2Cpp support helpers -----------------------------------\n\nusing namespace std;\n",
            "namespace shapes {\n\nint half(int n) {",
            "cout << \"half\" << \" \" << shapes::half(9) << '\\n';",
            // *Fast unchecked access* on *set item* and *item of*
            // (w4-editor-tools.md §7).
            "numbers[0] = ",
            "numbers[static_cast<size_t>(first)]",
            // The ⚙ popover's `static` and `constexpr` on *create*.
            "static constexpr int first = 0;",
            // *format … with*: `b2c::format` under C++17, `std::format`
            // (short after `using namespace std;`) under C++20 (03 §3.7.4).
            if standard == CppStandard::Cpp17 {
                "cout << b2c::format(\"format {}|{:>3}|{:.2f}|{:x}|{:^7}|\", who, age, 3.14159, 255, true)"
            } else {
                "cout << format(\"format {}|{:>3}|{:.2f}|{:x}|{:^7}|\", who, age, 3.14159, 255, true)"
            },
        ] {
            assert!(source.contains(needle), "{needle} not in\n{source}");
        }
        let path = dir.join(format!("every_block{}.cpp", &flag[5..]));
        std::fs::write(&path, &source).unwrap();
        let path_without = dir.join(format!("every_block_without{}.cpp", &flag[5..]));
        std::fs::write(&path_without, &without).unwrap();
        for (index, gxx) in compilers.iter().enumerate() {
            let capable = standard == CppStandard::Cpp17 || has_std_format(gxx, dir);
            let (path, source, expected) = if capable {
                (&path, &source, EVERY_BLOCK_OUTPUT)
            } else {
                (&path_without, &without, expected_without.as_str())
            };
            let folder = dir.join(format!("{}-{index}", &flag[5..]));
            std::fs::create_dir(&folder).unwrap();
            let program = folder.join("every_block");
            let output = command(gxx)
                .arg(flag)
                .args(STRICT)
                .arg(path)
                .arg("-o")
                .arg(&program)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{} {flag} rejected the program:\n{}\n--- source ---\n{source}",
                gxx.display(),
                String::from_utf8_lossy(&output.stderr)
            );
            let mut run = command(&program)
                .arg("an argument")
                .current_dir(&folder)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            run.stdin
                .take()
                .unwrap()
                .write_all(EVERY_BLOCK_INPUT.as_bytes())
                .unwrap();
            let run = run.wait_with_output().unwrap();
            assert!(run.status.success(), "{} {flag}: {:?}", gxx.display(), run.status);
            let stdout = String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n");
            assert_eq!(stdout, expected, "{} {flag}", gxx.display());
        }
    }
}

// ---- format … with (w4-editor-tools.md §7) ----------------------------------------

/// The first project of [`format_writes_the_same_text_in_both_forms`]:
/// *print (format "{} scored {:.1f} {}{:>4}|" with (name) (score) (letter) (done))*.
const FORMAT_PROJECT: &str = r#"{
  "format": "blocks2cpp/project",
  "formatVersion": 1,
  "generator": {"app": "1.0.0", "catalog": "1.3.0"},
  "project": {"id": "p", "name": "Format", "language": {"standard": "c++20"}},
  "modules": [{"id": "m", "name": "main", "workspace": {"blocks": [{
    "id": "b_main", "type": "program.main", "v": 1,
    "statements": {"BODY": [
      {"id": "b1", "type": "var.declare", "v": 1,
       "fields": {"TYPE": "std::string", "NAME": {"sym": "s_name", "name": "name"}},
       "inputs": {"VALUE": {"expr": [{"str": "Ann"}]}}},
      {"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"block": {
         "id": "b3", "type": "text.format", "v": 1, "extra": {"itemCount": 4},
         "fields": {"FORMAT": "{} scored {:.1f} {}{:>4}| {{ok}}"},
         "inputs": {
           "ITEM0": {"expr": [{"ref": "s_name"}]},
           "ITEM1": {"expr": [{"num": "9.25"}]},
           "ITEM2": {"expr": [{"chr": "A"}]},
           "ITEM3": {"expr": [{"kw": "true"}]}
         }
       }}}}
    ]}
  }]}}]
}"#;

/// Whether `gxx` has `std::format` under C++20 (GCC 13 and later).
fn has_std_format(gxx: &Path, dir: &Path) -> bool {
    let probe = dir.join("probe.cpp");
    std::fs::write(
        &probe,
        "#include <format>\nint main() { return std::format(\"{}\", 1).size() == 1 ? 0 : 1; }\n",
    )
    .unwrap();
    command(gxx)
        .args(["-std=c++20", "-fsyntax-only"])
        .arg(&probe)
        .output()
        .is_ok_and(|output| output.status.success())
}

/// The cases of [`format_writes_the_same_text_in_both_forms`]: a pattern,
/// its values as expression tokens, and what `std::format` writes.
const FORMAT_CASES: &[(&str, &str, &str)] = &[
    (
        "{:>6}|{:<6}|{:^6}|",
        r#"[[{"num": "42"}], [{"num": "42"}], [{"num": "42"}]]"#,
        "    42|42    |  42  |",
    ),
    (
        "{:*^7}|{:05}|{:+<4}|",
        r#"[[{"num": "42"}], [{"op": "-"}, {"num": "42"}], [{"str": "ab"}]]"#,
        "**42***|-0042|ab++|",
    ),
    (
        "{:x}|{:X}|{:o}|{:b}|{:08b}",
        r#"[[{"num": "255"}], [{"num": "255"}], [{"num": "8"}], [{"num": "5"}], [{"num": "5"}]]"#,
        "ff|FF|10|101|00000101",
    ),
    (
        "{:x}|{:d}|{:c}{:c}",
        r#"[[{"op": "-"}, {"num": "255"}], [{"num": "7"}], [{"num": "72"}], [{"num": "105"}]]"#,
        "-ff|7|Hi",
    ),
    (
        "{}|{}|{}|{}",
        r#"[[{"num": "3.14159"}], [{"num": "0.1"}], [{"num": "1234567.0"}], [{"num": "0.0001"}]]"#,
        "3.14159|0.1|1234567|1e-04",
    ),
    (
        "{:.2f}|{:8.3f}|{:e}|{:.2E}|{:g}|{:.3}",
        r#"[[{"num": "3.14159"}], [{"num": "3.14159"}], [{"num": "3.14159"}], [{"num": "3.14159"}], [{"num": "3.14159"}], [{"num": "3.14159"}]]"#,
        "3.14|   3.142|3.141590e+00|3.14E+00|3.14159|3.14",
    ),
    (
        "{:08.2f}|{:<8.1f}|{:^9}|",
        r#"[[{"op": "-"}, {"num": "3.14159"}], [{"num": "2.25"}], [{"num": "0.5"}]]"#,
        "-0003.14|2.2     |   0.5   |",
    ),
    (
        "{}|{:>3}|{:d}|{:x}|{}|{:>6}|{:d}",
        r#"[[{"chr": "A"}], [{"chr": "B"}], [{"chr": "A"}], [{"chr": "A"}], [{"kw": "true"}], [{"kw": "false"}], [{"kw": "true"}]]"#,
        "A|  B|65|41|true| false|1",
    ),
    (
        "{:.3}|{:>5.2}|{:-^8}|{{x}}",
        r#"[[{"str": "abcdef"}], [{"str": "xyz"}], [{"str": "hi"}]]"#,
        "abc|   xy|---hi---|{x}",
    ),
    (
        "{:0>4}|{:<05}|{}",
        r#"[[{"num": "7"}], [{"num": "7"}], [{"ref": "s_name"}]]"#,
        "0007|7    |Ann",
    ),
];

/// A C++20 project that prints each of [`FORMAT_CASES`] on a line of its
/// own, after creating `name` ("Ann").
fn format_cases_project() -> b2c_model::Document {
    let mut body = vec![serde_json::json!({
        "id": "b_name", "type": "var.declare", "v": 1,
        "fields": {"TYPE": "std::string", "NAME": {"sym": "s_name", "name": "name"}},
        "inputs": {"VALUE": {"expr": [{"str": "Ann"}]}}
    })];
    for (index, (pattern, values, _)) in FORMAT_CASES.iter().enumerate() {
        let values: Vec<serde_json::Value> = serde_json::from_str(values).unwrap();
        let inputs: serde_json::Map<String, serde_json::Value> = values
            .into_iter()
            .enumerate()
            .map(|(item, tokens)| (format!("ITEM{item}"), serde_json::json!({ "expr": tokens })))
            .collect();
        body.push(serde_json::json!({
            "id": format!("b_print{index}"), "type": "io.print", "v": 1, "extra": {"itemCount": 1},
            "inputs": {"ITEM0": {"block": {
                "id": format!("b_format{index}"), "type": "text.format", "v": 1,
                "extra": {"itemCount": inputs.len()},
                "fields": {"FORMAT": pattern},
                "inputs": inputs
            }}}
        }));
    }
    let project = serde_json::json!({
        "format": "blocks2cpp/project",
        "formatVersion": 1,
        "generator": {"app": "1.0.0", "catalog": "1.3.0"},
        "project": {"id": "p", "name": "Format", "language": {"standard": "c++20"}},
        "modules": [{"id": "m", "name": "main", "workspace": {"blocks": [{
            "id": "b_main", "type": "program.main", "v": 1, "statements": {"BODY": body}
        }]}}]
    });
    b2c_model::load(&serde_json::to_vec(&project).unwrap()).unwrap()
}

/// The one file `document` generates for `standard`, through the stages a
/// build runs, none of which may report anything.
fn checked_source(document: &b2c_model::Document, standard: CppStandard) -> String {
    let mut document = document.clone();
    document.project.language.standard = standard;
    let catalog = b2c_catalog::core_catalog();
    let resolved = b2c_catalog::resolve_report(&document, catalog);
    assert!(resolved.diagnostics.is_empty(), "{:#?}", resolved.diagnostics);
    let analysis = b2c_lang::analyze_checked_with(
        &resolved.document,
        &resolved.diagnostics,
        &resolved.unchecked,
        catalog.sigs(),
    );
    assert!(analysis.diagnostics.is_empty(), "{:#?}", analysis.diagnostics);
    let generation = crate::generate_with_report(&analysis.program, &CodegenOptions::default());
    assert_eq!(generation.placeholders, 0);
    let [file] = generation.project.files.as_slice() else {
        panic!("one file expected");
    };
    file.contents.clone()
}

/// Builds `source` with `gxx` and `flag` at the strict level, runs it and
/// gives back what it printed.
fn build_and_run(gxx: &Path, flag: &str, source: &str, dir: &Path, name: &str) -> String {
    let path = dir.join(format!("{name}.cpp"));
    std::fs::write(&path, source).unwrap();
    let program = dir.join(name);
    let output = command(gxx)
        .arg(flag)
        .args(STRICT)
        .arg(&path)
        .arg("-o")
        .arg(&program)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{} {flag} rejected the program:\n{}\n--- source ---\n{source}",
        gxx.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let run = command(&program).output().unwrap();
    assert!(run.status.success(), "{} {flag}: {:?}", gxx.display(), run.status);
    String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n")
}

/// *format … with* is `std::format` under C++20 and `b2c::format`, the
/// `std::ostringstream` helper, under C++17 (03 §3.7.4): C++20's form is
/// built with every g++ that has `std::format` (GCC 13 on), C++17's with
/// every g++ (GCC 11 on, under C++17 and C++20), and each prints what
/// `std::format` writes.
#[test]
fn format_writes_the_same_text_in_both_forms() {
    let catalog = b2c_catalog::core_catalog();
    let simple = b2c_model::load(FORMAT_PROJECT.as_bytes()).unwrap();
    let cases = format_cases_project();
    let mut expected = String::from("Ann scored 9.2 Atrue| {ok}\n");
    for (_, _, line) in FORMAT_CASES {
        expected.push_str(line);
        expected.push('\n');
    }
    let new = checked_source(&simple, CppStandard::Cpp20);
    for needle in [
        "#include <format>",
        r#"std::format("{} scored {:.1f} {}{:>4}| {{ok}}", name, 9.25, 'A', true)"#,
    ] {
        assert!(new.contains(needle), "{needle} not in\n{new}");
    }
    let old = checked_source(&simple, CppStandard::Cpp17);
    assert!(
        old.contains(r#"b2c::format("{} scored {:.1f} {}{:>4}| {{ok}}", name, 9.25, 'A', true)"#),
        "{old}"
    );
    assert!(!old.contains("<format>"), "{old}");
    // Under C++17 the catalog stage no longer refuses the block: it has an
    // older form (`requires` with `fallback`).
    let mut document = simple.clone();
    document.project.language.standard = CppStandard::Cpp17;
    assert!(
        b2c_catalog::resolve_report(&document, catalog)
            .diagnostics
            .is_empty()
    );

    let dir = tempfile::tempdir().unwrap();
    let programs = |standard| {
        [
            checked_source(&simple, standard),
            checked_source(&cases, standard),
        ]
    };
    let (mut new_built, mut old_built) = (0, 0);
    for (index, gxx) in compilers().iter().enumerate() {
        for (run, (flag, standard)) in [
            ("-std=c++17", CppStandard::Cpp17),
            ("-std=c++20", CppStandard::Cpp17),
            ("-std=c++20", CppStandard::Cpp20),
        ]
        .into_iter()
        .enumerate()
        {
            if standard == CppStandard::Cpp20 && !has_std_format(gxx, dir.path()) {
                continue;
            }
            let mut stdout = String::new();
            for (part, program) in programs(standard).iter().enumerate() {
                let name = format!("format_{index}_{run}_{part}");
                stdout.push_str(&build_and_run(gxx, flag, program, dir.path(), &name));
            }
            assert_eq!(stdout, expected, "{} {flag} {standard:?}", gxx.display());
            if standard == CppStandard::Cpp20 {
                new_built += 1;
            } else {
                old_built += 1;
            }
        }
    }
    if std::env::var_os("B2C_REQUIRE_GXX").is_some() {
        eprintln!("format … with: std::format built with {new_built}, b2c::format with {old_built} g++ runs");
    }
}

// ---- constexpr decimal numbers (w4-editor-tools.md §7.1) ---------------------

/// Global decimal constants, one read by the other, and `constexpr` locals
/// that read a `constexpr` local and a global decimal constant.
const CONSTEXPR_DOUBLES: &str = r#"{
  "format": "blocks2cpp/project",
  "formatVersion": 1,
  "generator": {"app": "1.0.0", "catalog": "1.3.0"},
  "project": {"id": "p", "name": "Constexpr", "language": {"standard": "c++20"}},
  "modules": [{"id": "m", "name": "main", "workspace": {"blocks": [
    {"id": "g1", "type": "var.global", "v": 1,
     "fields": {"KIND": "constant", "NAME": {"sym": "s_rate", "name": "RATE"}, "TYPE": "double"},
     "inputs": {"VALUE": {"expr": [{"num": "0.5"}]}}},
    {"id": "g2", "type": "var.global", "v": 1,
     "fields": {"KIND": "constant", "NAME": {"sym": "s_whole", "name": "WHOLE"}, "TYPE": "double"},
     "inputs": {"VALUE": {"expr": [{"ref": "s_rate"}, {"op": "*"}, {"num": "2.0"}]}}},
    {"id": "b_main", "type": "program.main", "v": 1,
     "statements": {"BODY": [
      {"id": "b1", "type": "var.declare", "v": 1,
       "fields": {"CONSTEXPR": true, "TYPE": "double", "NAME": {"sym": "s_quarter", "name": "quarter"}},
       "inputs": {"VALUE": {"expr": [{"num": "0.25"}]}}},
      {"id": "b2", "type": "var.declare", "v": 1,
       "fields": {"CONSTEXPR": true, "TYPE": "double", "NAME": {"sym": "s_half", "name": "half"}},
       "inputs": {"VALUE": {"expr": [{"ref": "s_quarter"}, {"op": "*"}, {"num": "2.0"}]}}},
      {"id": "b3", "type": "var.declare", "v": 1,
       "fields": {"CONSTEXPR": true, "TYPE": "double", "NAME": {"sym": "s_scaled", "name": "scaled"}},
       "inputs": {"VALUE": {"expr": [{"ref": "s_rate"}, {"op": "*"}, {"num": "4.0"}]}}},
      {"id": "b4", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_half"}]}}},
      {"id": "b5", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_scaled"}]}}},
      {"id": "b6", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_whole"}]}}}
    ]}}
  ]}}]
}"#;

/// A `constexpr` decimal number read in another `constexpr` value is a
/// constant expression, as C++ has it: the analyser accepts it, and every
/// g++ here builds and runs the program under C++17 and C++20.
#[test]
fn a_constexpr_decimal_number_reads_another_on_every_gxx() {
    let document = b2c_model::load(CONSTEXPR_DOUBLES.as_bytes()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for (flag, standard) in [
        ("-std=c++17", CppStandard::Cpp17),
        ("-std=c++20", CppStandard::Cpp20),
    ] {
        let source = checked_source(&document, standard);
        for needle in [
            "constexpr double RATE = 0.5;",
            "constexpr double WHOLE = RATE * 2.0;",
            "constexpr double half = quarter * 2.0;",
            "constexpr double scaled = RATE * 4.0;",
        ] {
            assert!(source.contains(needle), "{needle} not in\n{source}");
        }
        for (index, gxx) in compilers().iter().enumerate() {
            let name = format!("constexpr_{index}{}", &flag[5..]);
            let stdout = build_and_run(gxx, flag, &source, dir.path(), &name);
            assert_eq!(stdout, "0.5\n2\n1\n", "{} {flag}", gxx.display());
        }
    }
}

// ---- globals of type auto (w2.md §1.9) ---------------------------------------

/// Globals of type `auto`: `total` reads `base`, which comes after it by
/// block ID; a decimal constant and a text constant.
const AUTO_GLOBALS: &str = r#"{
  "format": "blocks2cpp/project",
  "formatVersion": 1,
  "generator": {"app": "1.0.0", "catalog": "1.3.0"},
  "project": {"id": "p", "name": "Auto globals", "language": {"standard": "c++20"}},
  "modules": [{"id": "m", "name": "main", "workspace": {"blocks": [
    {"id": "g1", "type": "var.global", "v": 1,
     "fields": {"KIND": "variable", "NAME": {"sym": "s_total", "name": "total"}, "TYPE": "auto"},
     "inputs": {"VALUE": {"expr": [{"ref": "s_base"}, {"op": "*"}, {"num": "2"}]}}},
    {"id": "g2", "type": "var.global", "v": 1,
     "fields": {"KIND": "variable", "NAME": {"sym": "s_base", "name": "base"}, "TYPE": "auto"},
     "inputs": {"VALUE": {"expr": [{"num": "3"}]}}},
    {"id": "g3", "type": "var.global", "v": 1,
     "fields": {"KIND": "constant", "NAME": {"sym": "s_rate", "name": "kRate"}, "TYPE": "auto"},
     "inputs": {"VALUE": {"expr": [{"num": "1.5"}]}}},
    {"id": "g4", "type": "var.global", "v": 1,
     "fields": {"KIND": "constant", "NAME": {"sym": "s_name", "name": "kName"}, "TYPE": "auto"},
     "inputs": {"VALUE": {"expr": [{"str": "Ann"}]}}},
    {"id": "b_main", "type": "program.main", "v": 1,
     "statements": {"BODY": [
      {"id": "b1", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_total"}]}}},
      {"id": "b2", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_rate"}]}}},
      {"id": "b3", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_name"}]}}},
      {"id": "b4", "type": "var.set", "v": 1, "fields": {"VAR": {"ref": "s_total"}},
       "inputs": {"VALUE": {"expr": [{"ref": "s_total"}, {"op": "+"}, {"ref": "s_base"}]}}},
      {"id": "b5", "type": "io.print", "v": 1, "extra": {"itemCount": 1},
       "inputs": {"ITEM0": {"expr": [{"ref": "s_total"}]}}}
    ]}}
  ]}}]
}"#;

/// A global of type `auto` is printed `auto`, as *create*'s is, with
/// `constexpr` or `const` for a constant and quoted text made a
/// `std::string`; one read by another is printed first. Every g++ here
/// builds and runs the program under C++17 and C++20.
#[test]
fn globals_of_type_auto_print_auto_on_every_gxx() {
    let document = b2c_model::load(AUTO_GLOBALS.as_bytes()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for (flag, standard) in [
        ("-std=c++17", CppStandard::Cpp17),
        ("-std=c++20", CppStandard::Cpp20),
    ] {
        let source = checked_source(&document, standard);
        for needle in [
            "#include <string>\n",
            "auto base = 3;\nauto total = base * 2;\n",
            "constexpr auto kRate = 1.5;\n",
            "const auto kName = std::string(\"Ann\");\n",
        ] {
            assert!(source.contains(needle), "{needle} not in\n{source}");
        }
        for (index, gxx) in compilers().iter().enumerate() {
            let name = format!("auto_globals_{index}{}", &flag[5..]);
            let stdout = build_and_run(gxx, flag, &source, dir.path(), &name);
            assert_eq!(stdout, "6\n1.5\nAnn\n9\n", "{} {flag}", gxx.display());
        }
    }
}
