/**
 * The closed table of library names a slot may use (docs/plans/m3-contracts/expr-slots.md §2.1,
 * decision EXP-4): the C++ names of the milestone M3 blocks that a typed expression can stand for.
 * The lexer stores each as one `kw` token with its qualified C++ spelling (`{"kw": "std::sqrt"}`,
 * `{"kw": "size"}` after `.`); a name outside the table is never a `kw` (it is a `text` token, and
 * the slot a draft), so a slot cannot name a library function no block offers.
 *
 * Each entry names the catalog block (and dropdown option) that writes the same C++, and
 * library.test.ts holds every one of them to the generated catalog. The Rust parser reads the same
 * table (`crates/b2c-lang/src/library.rs`), and a test there holds the two equal, name for name and
 * in this order.
 */

/** A library name and the block that writes the same C++. */
export interface LibraryEntry {
  /** The C++ spelling the token stores: qualified for a free function, plain for a member. */
  readonly name: string;
  /** The catalog block. */
  readonly block: string;
  /** The value of the block's `FN` dropdown that gives this name, when the block has one. */
  readonly option?: string;
}

/** The free functions, by their qualified names. */
export const LIBRARY_FUNCTIONS: readonly LibraryEntry[] = [
  { name: 'std::sqrt', block: 'math.fn', option: 'sqrt' },
  { name: 'std::cbrt', block: 'math.fn', option: 'cbrt' },
  { name: 'std::exp', block: 'math.fn', option: 'exp' },
  { name: 'std::log', block: 'math.fn', option: 'log' },
  { name: 'std::log10', block: 'math.fn', option: 'log10' },
  { name: 'std::sin', block: 'math.fn', option: 'sin' },
  { name: 'std::cos', block: 'math.fn', option: 'cos' },
  { name: 'std::tan', block: 'math.fn', option: 'tan' },
  { name: 'std::asin', block: 'math.fn', option: 'asin' },
  { name: 'std::acos', block: 'math.fn', option: 'acos' },
  { name: 'std::atan', block: 'math.fn', option: 'atan' },
  { name: 'std::floor', block: 'math.fn', option: 'floor' },
  { name: 'std::ceil', block: 'math.fn', option: 'ceil' },
  { name: 'std::round', block: 'math.fn', option: 'round' },
  { name: 'std::abs', block: 'math.abs' },
  { name: 'std::pow', block: 'math.fn_two', option: 'pow' },
  { name: 'std::atan2', block: 'math.fn_two', option: 'atan2' },
  { name: 'std::hypot', block: 'math.fn_two', option: 'hypot' },
  { name: 'std::min', block: 'math.minmax', option: 'min' },
  { name: 'std::max', block: 'math.minmax', option: 'max' },
  { name: 'std::clamp', block: 'math.clamp' },
  { name: 'std::to_string', block: 'text.as_text' },
  { name: 'std::stoi', block: 'text.to_number' },
  { name: 'std::stod', block: 'text.to_number' },
];

/** The member functions, by their plain names (they follow `.`). */
export const LIBRARY_MEMBERS: readonly LibraryEntry[] = [
  { name: 'size', block: 'coll.length' },
  { name: 'length', block: 'text.length' },
  { name: 'empty', block: 'coll.is_empty' },
  { name: 'at', block: 'coll.item' },
  { name: 'front', block: 'coll.next' },
  { name: 'top', block: 'coll.next' },
  { name: 'contains', block: 'coll.contains' },
  { name: 'substr', block: 'text.part' },
];

/** The library type a slot may name (in a cast's `< >`), by its qualified name. */
export const LIBRARY_TYPES: readonly string[] = ['std::string'];

const FUNCTION_NAMES: ReadonlySet<string> = new Set(LIBRARY_FUNCTIONS.map((entry) => entry.name));
const MEMBER_NAMES: ReadonlySet<string> = new Set(LIBRARY_MEMBERS.map((entry) => entry.name));
const TYPE_NAMES: ReadonlySet<string> = new Set(LIBRARY_TYPES);

/** Whether a qualified name (`std::sqrt`, `std::string`) is a free function or type of the table. */
export function isLibraryName(qualified: string): boolean {
  return FUNCTION_NAMES.has(qualified) || TYPE_NAMES.has(qualified);
}

/** Whether a plain name (`size`) is a member function of the table. */
export function isLibraryMember(name: string): boolean {
  return MEMBER_NAMES.has(name);
}
