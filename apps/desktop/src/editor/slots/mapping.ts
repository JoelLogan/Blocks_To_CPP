/**
 * The mapping between a slot's expression and blocks (docs/plans/m3-contracts/expr-slots.md §2.3):
 * what *Expand into blocks* builds for each node of the tree the core's `slot_parse` gives, and the
 * tokens *Collapse to text* writes for a block subtree. Both directions work on project data
 * (`BdmBlock` trees and token lists), not on Blockly blocks: ./expand.ts and ./collapse.ts put the
 * result on the canvas.
 *
 * | Node | Block |
 * | --- | --- |
 * | `num`, `-num` | *number* (`math.number`), the text as stored |
 * | `str`, `chr` | `text.literal`, `text.char` |
 * | `bool` | `logic.boolean` |
 * | `ref` of a variable or parameter | `var.get` |
 * | `ref` of an enumerator | `type.enum_value` |
 * | `call` of a function | `func.call` |
 * | `+ - * / %` | `math.arithmetic`, or `text.join` for `+` when both operands are text |
 * | `< <= > >= == !=` | `math.compare` |
 * | `&&`, `\|\|` | `logic.operation` (a chain of one operator is one block) |
 * | `!` | `logic.not` |
 * | `?:` | `logic.ternary` |
 * | `x[i]`, `x.at(i)` | `coll.item` on a variable list, deque or map, `text.letter` on text |
 * | `x.size()`, `.length()`, `.empty()` | `coll.length` / `text.length`, `coll.is_empty` |
 * | `o.f` | `type.field` |
 * | `static_cast<T>(v)` | `math.convert` (to `int` or `double`, the types the block offers) |
 * | `{a, b}` | `coll.list_of` |
 * | `std::sqrt(x)` and the library's other free functions | `math.fn`, `math.abs`, `math.minmax`, `math.fn_two`, `math.clamp`, `text.as_text`, `text.to_number` |
 *
 * - **Leaves.** Inside an expanded tree, a literal, a signed number and a variable stay as the
 *   one-token slot of their input (an editable literal or a variable menu): *Expand* on
 *   `a * (b + 1)` gives two blocks. Only a whole slot that is one of them becomes its block.
 * - **No block.** A node with no block (a bitwise operator or a shift, a unary `-` or `~` on
 *   something other than a number, `+` with one text operand, a member call on something other
 *   than a variable) stays as tokens in its parent's input: its range of the slot's tokens, outer
 *   parentheses removed.
 * - **Collapse** writes a subtree's tokens with the parentheses precedence needs and no others,
 *   `&&`, `||` and `!` for *and*, *or* and *not*. It is offered only when the subtree loses nothing
 *   (decision EXP-11): every block is in the table with fields a node gives, no block has a
 *   comment, is disabled or collapsed, or has a ⚙ setting other than its default, every slot in it
 *   parses and is not a draft, and *Expand* of the tokens written gives the same expression again
 *   ({@link collapseTokens}), so a *join* holds text only, *item of* is on a list, deque or map and
 *   *convert* goes to `int` or `double`. A *join*, *and* or *or* first in another of its kind is
 *   written in parentheses (`(a + b) + c`), so *Expand* keeps the two blocks.
 * - **Enum values** are expanded (`Color::red` in a slot is `B2C-E0207`: the analysis wants the
 *   *enum value* block) but never collapsed, since the slot would then be that error.
 */
import type {
  BdmBlock,
  FieldValue,
  InputValue,
  JsonValue,
  SlotNode,
  SlotParse,
  TokenJson,
} from '@blocks2cpp/b2c-core-wasm';
import {
  LIBRARY_FUNCTIONS,
  MAX_EXPR_TOKENS,
  NO_FACTS,
  catalogBlock,
  inClass,
  parseType,
  type BlockDefJson,
  type StaticType,
  type SymbolInfo,
} from '@blocks2cpp/blockly-ext';

import { stableJson } from '../sync/bdmTree';
import { valueInputDef } from '../sync/catalog';
import { valueInputs } from '../toolbox/presets';

/** What the mapping reads besides the tokens: the core's parse and the symbols of references. */
export interface MappingContext {
  /** The core's `slot_parse` of a token list (not a draft), or null when no core answers. */
  readonly parse: (tokens: readonly TokenJson[]) => SlotParse | null;
  /** The symbol a `ref` token names, or null when it is not known. */
  readonly symbol: (id: string) => SymbolInfo | null;
}

/** `+ - * / %` and *arithmetic*'s `OP`. */
const ARITHMETIC: Readonly<Record<string, string>> = {
  '+': 'add',
  '-': 'sub',
  '*': 'mul',
  '/': 'div',
  '%': 'mod',
};

/** `< <= > >= == !=` and *compare*'s `OP`. */
const COMPARE: Readonly<Record<string, string>> = {
  '<': 'lt',
  '<=': 'le',
  '>': 'gt',
  '>=': 'ge',
  '==': 'eq',
  '!=': 'ne',
};

/** `&& ||` and *and/or*'s `OP`. */
const LOGIC: Readonly<Record<string, string>> = { '&&': 'and', '||': 'or' };

/** The inverse of a table: the option's operator. */
function inverse(table: Readonly<Record<string, string>>): Readonly<Record<string, string>> {
  return Object.fromEntries(Object.entries(table).map(([op, option]) => [option, op]));
}

const ARITHMETIC_OP = inverse(ARITHMETIC);
const COMPARE_OP = inverse(COMPARE);
const LOGIC_OP = inverse(LOGIC);

/** The inputs of each block that a library call fills, in argument order. */
const LIBRARY_INPUTS: Readonly<Record<string, readonly string[]>> = {
  'math.fn': ['VALUE'],
  'math.abs': ['VALUE'],
  'math.fn_two': ['A', 'B'],
  'math.minmax': ['A', 'B'],
  'math.clamp': ['VALUE', 'LOW', 'HIGH'],
  'text.as_text': ['VALUE'],
  'text.to_number': ['TEXT'],
};

/** `text.to_number`'s `TO` for each of its library names. */
const TO_NUMBER: Readonly<Record<string, string>> = { 'std::stoi': 'int', 'std::stod': 'double' };

/** The types *convert* offers (its `TO` field). */
const CONVERT_TYPES: ReadonlySet<string> = new Set(['int', 'double']);

/** The types a slot's `static_cast` takes (03 §3.4, decision EXP-5). */
const CAST_TYPES: ReadonlySet<string> = new Set(['int', 'double', 'char', 'bool']);

/** The kinds of symbol `var.get` reads. */
const VARIABLE_KINDS: ReadonlySet<string> = new Set([
  'variable',
  'parameter',
  'loopVariable',
  'global',
]);

/** The most parts of each variadic block (its count's catalog maximum). */
function maxCount(type: string, extra: string): number {
  return catalogBlock(type)?.extra.find((key) => key.name === extra)?.max ?? 0;
}

/** Precedence levels, lowest first (03 §3.4's grammar, as C++ has them). */
const PREC = {
  cond: 1,
  unary: 12,
  postfix: 13,
  primary: 14,
} as const;

const BINARY_PREC: Readonly<Record<string, number>> = {
  '||': 2,
  '&&': 3,
  '|': 4,
  '^': 5,
  '&': 6,
  '==': 7,
  '!=': 7,
  '<': 8,
  '<=': 8,
  '>': 8,
  '>=': 8,
  '<<': 9,
  '>>': 9,
  '+': 10,
  '-': 10,
  '*': 11,
  '/': 11,
  '%': 11,
};

/** How tightly a node binds (the inner node of a parenthesised one). */
function precedenceOf(node: SlotNode): number {
  switch (node.k) {
    case 'binary':
      return BINARY_PREC[node.op ?? ''] ?? PREC.cond;
    case 'cond':
      return PREC.cond;
    case 'unary':
      return PREC.unary;
    case 'call':
    case 'index':
    case 'member':
    case 'method':
    case 'lib':
    case 'cast':
      return PREC.postfix;
    default:
      return PREC.primary;
  }
}

/** Whether a token is the operator `op`. */
function isOp(token: TokenJson | undefined, op: string): boolean {
  return token !== undefined && 'op' in token && token.op === op;
}

/**
 * The range `start`..`end` of `tokens` without the parentheses that wrap all of it (`((a + b))` →
 * `a + b`; `(a) + (b)` is not wrapped).
 */
export function unwrapped(
  tokens: readonly TokenJson[],
  start: number,
  end: number,
): { readonly start: number; readonly end: number } {
  let from = start;
  let to = end;
  while (to - from >= 2 && isOp(tokens[from], '(') && isOp(tokens[to - 1], ')')) {
    let depth = 0;
    let wraps = true;
    for (let at = from; at < to; at += 1) {
      if (isOp(tokens[at], '(')) {
        depth += 1;
      } else if (isOp(tokens[at], ')')) {
        depth -= 1;
        if (depth === 0 && at < to - 1) {
          wraps = false;
          break;
        }
      }
    }
    if (!wraps) {
      break;
    }
    from += 1;
    to -= 1;
  }
  return { start: from, end: to };
}

const TEXT_TYPE = parseType('std::string');
const CHAR_TYPE = parseType('char');
const INT_TYPE = parseType('int');
const DOUBLE_TYPE = parseType('double');
const BOOL_TYPE = parseType('bool');

/** Whether a type is `std::string`. */
function isText(type: StaticType | null): boolean {
  return type !== null && type.kind === 'prim' && type.name === 'std::string';
}

/** Whether a type is a library type in `cls` (`collection`, `indexable`). */
function isIn(type: StaticType | null, cls: 'collection' | 'indexable'): boolean {
  return type !== null && type.kind === 'lib' && inClass(type, cls, NO_FACTS) === true;
}

/** The type of an item of a value of `type` (`[ ]`, `.at`), or null. */
function itemType(type: StaticType | null): StaticType | null {
  if (type === null) {
    return null;
  }
  if (isText(type)) {
    return CHAR_TYPE;
  }
  if (type.kind !== 'lib') {
    return null;
  }
  return (type.name === 'std::map' ? type.args[1] : type.args[0]) ?? null;
}

/** Whether a number literal is a `double` (a fraction or an exponent, not hex). */
function isDoubleLiteral(text: string): boolean {
  const plain = text.replace(/^[+-]/, '');
  return !/^0[xXbB]/.test(plain) && /[.eE]/.test(plain);
}

/** A block of the plan, as the project stores one (its ID new, or empty in a comparison). */
function blockNode(
  id: string,
  type: string,
  fields: Readonly<Record<string, FieldValue>>,
  inputs: Readonly<Record<string, InputValue>>,
  extra?: Readonly<Record<string, number>>,
): BdmBlock {
  const node: BdmBlock = { id, type, v: catalogBlock(type)?.version ?? 1 };
  if (extra !== undefined) {
    node.extra = { ...extra };
  }
  if (Object.keys(fields).length > 0) {
    node.fields = { ...fields };
  }
  if (Object.keys(inputs).length > 0) {
    node.inputs = { ...inputs };
  }
  return node;
}

/**
 * Plans the blocks of a parsed slot: one planner per slot, over its tokens. IDs come from
 * `newId` (empty in a comparison).
 */
class Planner {
  private readonly tokens: readonly TokenJson[];
  private readonly context: MappingContext;
  private readonly newId: () => string;

  constructor(tokens: readonly TokenJson[], context: MappingContext, newId: () => string) {
    this.tokens = tokens;
    this.context = context;
    this.newId = newId;
  }

  /** The node's tokens without the parentheses around it. */
  tokensOf(node: SlotNode): TokenJson[] {
    const { start, end } = unwrapped(this.tokens, node.start, node.end);
    return this.tokens.slice(start, end);
  }

  /** Whether the node is written in parentheses. */
  private wrapped(node: SlotNode): boolean {
    return unwrapped(this.tokens, node.start, node.end).start !== node.start;
  }

  /** The node's first token (inside its parentheses). */
  private first(node: SlotNode): TokenJson | undefined {
    return this.tokens[unwrapped(this.tokens, node.start, node.end).start];
  }

  /** The node's last token (inside its parentheses). */
  private last(node: SlotNode): TokenJson | undefined {
    return this.tokens[unwrapped(this.tokens, node.start, node.end).end - 1];
  }

  /** The symbol a node's first token names, when it is a `ref`. */
  private refSymbol(token: TokenJson | undefined): SymbolInfo | null {
    return token !== undefined && 'ref' in token ? this.context.symbol(token.ref) : null;
  }

  /** The variable a node is (a plain `ref` of one), or null. */
  private variable(node: SlotNode): SymbolInfo | null {
    if (node.k !== 'ref') {
      return null;
    }
    const symbol = this.refSymbol(this.first(node));
    return symbol !== null && VARIABLE_KINDS.has(symbol.kind) ? symbol : null;
  }

  /**
   * Whether a node stays as the one-token slot of its input inside an expanded tree: a literal, a
   * signed number literal, a variable.
   */
  isLeaf(node: SlotNode): boolean {
    switch (node.k) {
      case 'num':
      case 'str':
      case 'chr':
      case 'bool':
        return true;
      case 'ref':
        return this.variable(node) !== null;
      case 'unary':
        return this.signedNumber(node) !== null;
      default:
        return false;
    }
  }

  /** `-5` written as `-` and `5`: the number's text with its sign, or null. */
  private signedNumber(node: SlotNode): string | null {
    const [operand] = node.kids ?? [];
    if (node.op !== '-' || operand?.k !== 'num' || this.wrapped(operand)) {
      return null;
    }
    const token = this.first(operand);
    const text = token !== undefined && 'num' in token ? token.num : null;
    return text === null || /^[+-]/.test(text) ? null : `-${text}`;
  }

  /** The static type of a node, as far as its tokens and the symbols tell. */
  typeOf(node: SlotNode): StaticType | null {
    const kids = node.kids ?? [];
    const token = this.first(node);
    switch (node.k) {
      case 'num':
        return token !== undefined && 'num' in token && isDoubleLiteral(token.num)
          ? DOUBLE_TYPE
          : INT_TYPE;
      case 'str':
        return TEXT_TYPE;
      case 'chr':
        return CHAR_TYPE;
      case 'bool':
        return BOOL_TYPE;
      case 'ref': {
        const symbol = this.refSymbol(token);
        return symbol === null || symbol.kind === 'function' ? null : parseType(symbol.type);
      }
      case 'call': {
        const symbol = this.refSymbol(token);
        return symbol?.kind === 'function' ? parseType(symbol.returns ?? symbol.type) : null;
      }
      case 'unary':
        return node.op === '!' ? BOOL_TYPE : this.typeOfKid(kids[0]);
      case 'binary': {
        const op = node.op ?? '';
        if (op in COMPARE || op in LOGIC) {
          return BOOL_TYPE;
        }
        const left = this.typeOfKid(kids[0]);
        const right = this.typeOfKid(kids[1]);
        if (op === '+' && isText(left) && isText(right)) {
          return TEXT_TYPE;
        }
        if (!(op in ARITHMETIC)) {
          return INT_TYPE;
        }
        const isDouble = (type: StaticType | null): boolean =>
          type?.kind === 'prim' && type.name === 'double';
        return isDouble(left) || isDouble(right) ? DOUBLE_TYPE : left;
      }
      case 'cond':
        return this.typeOfKid(kids[1]);
      case 'index':
        return itemType(this.typeOfKid(kids[0]));
      case 'member':
        return this.typeOfMember(node);
      case 'method':
        return this.typeOfMethod(node);
      case 'cast':
        return node.op === undefined ? null : parseType(node.op);
      case 'lib':
        return this.typeOfLibrary(node);
      default:
        return null;
    }
  }

  private typeOfKid(kid: SlotNode | undefined): StaticType | null {
    return kid === undefined ? null : this.typeOf(kid);
  }

  private typeOfMember(node: SlotNode): StaticType | null {
    const field = this.refSymbol(this.last(node));
    return field?.kind === 'field' ? parseType(field.type) : null;
  }

  private typeOfMethod(node: SlotNode): StaticType | null {
    switch (node.op) {
      case 'size':
      case 'length':
        return INT_TYPE;
      case 'empty':
      case 'contains':
        return BOOL_TYPE;
      case 'substr':
        return TEXT_TYPE;
      default:
        return itemType(this.typeOfKid(node.kids?.[0]));
    }
  }

  private typeOfLibrary(node: SlotNode): StaticType | null {
    switch (node.op) {
      case 'std::to_string':
        return TEXT_TYPE;
      case 'std::stoi':
        return INT_TYPE;
      case 'std::stod':
        return DOUBLE_TYPE;
      case 'std::abs':
      case 'std::min':
      case 'std::max':
      case 'std::clamp':
        return this.typeOfKid(node.kids?.[0]);
      default:
        return DOUBLE_TYPE;
    }
  }

  /**
   * What a node gives the input it is in: its tokens when it is a leaf or has no block, else its
   * block.
   */
  value(node: SlotNode): InputValue {
    const block = this.isLeaf(node) ? null : this.block(node);
    return block === null ? { expr: this.tokensOf(node) } : { block };
  }

  /** The block of a whole slot: a leaf's block too. */
  root(node: SlotNode): BdmBlock | null {
    return this.isLeaf(node) ? this.leafBlock(node) : this.block(node);
  }

  private leafBlock(node: SlotNode): BdmBlock | null {
    const token = this.first(node);
    switch (node.k) {
      case 'num':
        return token !== undefined && 'num' in token
          ? blockNode(this.newId(), 'math.number', { VALUE: token.num }, {})
          : null;
      case 'str':
        return token !== undefined && 'str' in token
          ? blockNode(this.newId(), 'text.literal', { VALUE: token.str }, {})
          : null;
      case 'chr':
        return token !== undefined && 'chr' in token
          ? blockNode(this.newId(), 'text.char', { VALUE: token.chr }, {})
          : null;
      case 'bool':
        return token !== undefined && 'kw' in token
          ? blockNode(this.newId(), 'logic.boolean', { VALUE: token.kw }, {})
          : null;
      case 'ref':
        return token !== undefined && 'ref' in token
          ? blockNode(this.newId(), 'var.get', { VAR: { ref: token.ref } }, {})
          : null;
      case 'unary': {
        const text = this.signedNumber(node);
        return text === null ? null : blockNode(this.newId(), 'math.number', { VALUE: text }, {});
      }
      default:
        return null;
    }
  }

  /** The block of a node that is not a leaf, or null when it has none. */
  block(node: SlotNode): BdmBlock | null {
    const kids = node.kids ?? [];
    switch (node.k) {
      case 'ref':
        return this.enumValue(node);
      case 'call':
        return this.call(node);
      case 'unary':
        return node.op === '!' && kids[0] !== undefined
          ? blockNode(this.newId(), 'logic.not', {}, { A: this.value(kids[0]) })
          : null;
      case 'binary':
        return this.binary(node);
      case 'cond': {
        const [cond, then, otherwise] = kids;
        return cond === undefined || then === undefined || otherwise === undefined
          ? null
          : blockNode(
              this.newId(),
              'logic.ternary',
              {},
              { COND: this.value(cond), THEN: this.value(then), ELSE: this.value(otherwise) },
            );
      }
      case 'index':
        return this.item(kids[0], kids[1], false);
      case 'method':
        return this.method(node);
      case 'member':
        return this.member(node);
      case 'cast':
        return this.cast(node);
      case 'list':
        return this.list(node);
      case 'lib':
        return this.library(node);
      default:
        return null;
    }
  }

  private enumValue(node: SlotNode): BdmBlock | null {
    const token = this.first(node);
    const symbol = this.refSymbol(token);
    if (symbol?.kind !== 'enumerator' || symbol.owner === undefined) {
      return null;
    }
    return blockNode(
      this.newId(),
      'type.enum_value',
      { ENUM: { ref: symbol.owner }, VALUE: { ref: symbol.id } },
      {},
    );
  }

  private call(node: SlotNode): BdmBlock | null {
    const callee = this.first(node);
    const symbol = this.refSymbol(callee);
    const args = node.kids ?? [];
    if (
      symbol?.kind !== 'function' ||
      callee === undefined ||
      !('ref' in callee) ||
      args.length > maxCount('func.call', 'argCount')
    ) {
      return null;
    }
    const inputs: Record<string, InputValue> = {};
    args.forEach((arg, index) => {
      inputs[`ARG${String(index)}`] = this.value(arg);
    });
    return blockNode(this.newId(), 'func.call', { FUNC: { ref: callee.ref } }, inputs, {
      argCount: args.length,
    });
  }

  private binary(node: SlotNode): BdmBlock | null {
    const op = node.op ?? '';
    const [left, right] = node.kids ?? [];
    if (left === undefined || right === undefined) {
      return null;
    }
    const compare = COMPARE[op];
    if (compare !== undefined) {
      return blockNode(
        this.newId(),
        'math.compare',
        { OP: compare },
        { A: this.value(left), B: this.value(right) },
      );
    }
    const logic = LOGIC[op];
    if (logic !== undefined) {
      return this.variadic(node, 'logic.operation', { OP: logic }, (kid) => kid.op === op);
    }
    const arithmetic = ARITHMETIC[op];
    if (arithmetic === undefined) {
      return null;
    }
    if (op === '+') {
      const kind = this.plusKind(node);
      if (kind === 'join') {
        return this.variadic(node, 'text.join', {}, (kid) => this.plusKind(kid) === 'join');
      }
      if (kind === null) {
        return null;
      }
    }
    return blockNode(
      this.newId(),
      'math.arithmetic',
      { OP: arithmetic },
      { A: this.value(left), B: this.value(right) },
    );
  }

  /**
   * What `+` is: a *join* when both operands are text, *arithmetic* when both are known and neither
   * is, else null (text and a character, or an unknown type: no block says the same).
   */
  private plusKind(node: SlotNode): 'join' | 'arithmetic' | null {
    if (node.k !== 'binary' || node.op !== '+') {
      return null;
    }
    const left = this.typeOfKid(node.kids?.[0]);
    const right = this.typeOfKid(node.kids?.[1]);
    if (isText(left) && isText(right)) {
      return 'join';
    }
    return left === null || right === null || isText(left) || isText(right) ? null : 'arithmetic';
  }

  /**
   * A chain of one operator as one variadic block: the left operand is taken apart while it is the
   * same operator without parentheses (`a && b && c` is one *and*; `(a && b) && c` two).
   */
  private variadic(
    node: SlotNode,
    type: string,
    fields: Readonly<Record<string, FieldValue>>,
    same: (kid: SlotNode) => boolean,
  ): BdmBlock | null {
    const items: SlotNode[] = [];
    let at: SlotNode | undefined = node;
    while (at !== undefined) {
      const [left, right]: readonly (SlotNode | undefined)[] = at.kids ?? [];
      if (right !== undefined) {
        items.unshift(right);
      }
      if (left?.k === 'binary' && same(left) && !this.wrapped(left)) {
        at = left;
      } else {
        if (left !== undefined) {
          items.unshift(left);
        }
        at = undefined;
      }
    }
    if (items.length > maxCount(type, 'itemCount')) {
      return null;
    }
    const inputs: Record<string, InputValue> = {};
    items.forEach((item, index) => {
      inputs[`ITEM${String(index)}`] = this.value(item);
    });
    return blockNode(this.newId(), type, fields, inputs, { itemCount: items.length });
  }

  /** `x[i]` (`checked` false) and `x.at(i)` (true): *item of* on a variable, *letter of* on text. */
  private item(
    object: SlotNode | undefined,
    index: SlotNode | undefined,
    checked: boolean,
  ): BdmBlock | null {
    if (object === undefined || index === undefined) {
      return null;
    }
    const type = this.typeOf(object);
    if (isText(type)) {
      return blockNode(
        this.newId(),
        'text.letter',
        {},
        { INDEX: this.value(index), TEXT: this.value(object) },
      );
    }
    const list = this.variable(object);
    if (list === null || this.wrapped(object) || !isIn(type, 'indexable')) {
      return null;
    }
    return blockNode(
      this.newId(),
      'coll.item',
      checked ? { LIST: { ref: list.id } } : { LIST: { ref: list.id }, CHECKED: false },
      { INDEX: this.value(index) },
    );
  }

  private method(node: SlotNode): BdmBlock | null {
    const [object, ...args] = node.kids ?? [];
    if (object === undefined) {
      return null;
    }
    if (node.op === 'at') {
      return args.length === 1 ? this.item(object, args[0], true) : null;
    }
    if (args.length > 0) {
      return null;
    }
    const type = this.typeOf(object);
    const list = this.wrapped(object) ? null : this.variable(object);
    switch (node.op) {
      case 'size':
      case 'length':
        if (isText(type)) {
          return blockNode(this.newId(), 'text.length', {}, { TEXT: this.value(object) });
        }
        return node.op === 'size' && list !== null && isIn(type, 'collection')
          ? blockNode(this.newId(), 'coll.length', { LIST: { ref: list.id } }, {})
          : null;
      case 'empty':
        return list !== null && isIn(type, 'collection')
          ? blockNode(this.newId(), 'coll.is_empty', { LIST: { ref: list.id } }, {})
          : null;
      default:
        return null;
    }
  }

  private member(node: SlotNode): BdmBlock | null {
    const [object] = node.kids ?? [];
    const field = this.last(node);
    if (object === undefined || field === undefined || !('ref' in field)) {
      return null;
    }
    return this.refSymbol(field)?.kind === 'field'
      ? blockNode(
          this.newId(),
          'type.field',
          { MEMBER: { ref: field.ref } },
          {
            OBJ: this.value(object),
          },
        )
      : null;
  }

  private cast(node: SlotNode): BdmBlock | null {
    const [value] = node.kids ?? [];
    return value !== undefined && node.op !== undefined && CONVERT_TYPES.has(node.op)
      ? blockNode(this.newId(), 'math.convert', { TO: node.op }, { VALUE: this.value(value) })
      : null;
  }

  private list(node: SlotNode): BdmBlock | null {
    const items = node.kids ?? [];
    if (items.length > maxCount('coll.list_of', 'itemCount')) {
      return null;
    }
    const inputs: Record<string, InputValue> = {};
    items.forEach((item, index) => {
      inputs[`ITEM${String(index)}`] = this.value(item);
    });
    return blockNode(this.newId(), 'coll.list_of', {}, inputs, { itemCount: items.length });
  }

  private library(node: SlotNode): BdmBlock | null {
    const entry = LIBRARY_FUNCTIONS.find((candidate) => candidate.name === node.op);
    const names = entry === undefined ? undefined : LIBRARY_INPUTS[entry.block];
    const args = node.kids ?? [];
    if (entry === undefined || names?.length !== args.length) {
      return null;
    }
    const fields: Record<string, FieldValue> = {};
    if (entry.option !== undefined) {
      fields['FN'] = entry.option;
    }
    const to = TO_NUMBER[entry.name];
    if (to !== undefined) {
      fields['TO'] = to;
    }
    const inputs: Record<string, InputValue> = {};
    names.forEach((name, index) => {
      const arg = args[index];
      if (arg !== undefined) {
        inputs[name] = this.value(arg);
      }
    });
    return blockNode(this.newId(), entry.block, fields, inputs);
  }
}

/** The parse of a slot's tokens as the mapping reads it: its tree, or null when it does not parse. */
function treeOf(tokens: readonly TokenJson[], context: MappingContext): SlotNode | null {
  if (tokens.length === 0 || tokens.length > MAX_EXPR_TOKENS) {
    return null;
  }
  const parse = context.parse(tokens);
  return parse?.ok === true ? parse.tree : null;
}

/**
 * The blocks *Expand into blocks* builds for a slot holding `tokens` (not a draft), each with an ID
 * from `newId`, or null when the slot does not parse or its root has no block.
 */
export function expandTokens(
  tokens: readonly TokenJson[],
  context: MappingContext,
  newId: () => string,
): BdmBlock | null {
  const tree = treeOf(tokens, context);
  return tree === null ? null : new Planner(tokens, context, newId).root(tree);
}

/** How many blocks a tree has. */
export function countBlocks(node: BdmBlock): number {
  let count = 1;
  for (const value of Object.values(node.inputs ?? {})) {
    if ('block' in value) {
      count += countBlocks(value.block);
    }
  }
  return count;
}

// ---------------------------------------------------------------------------------------------
// Collapse

/** Tokens written for a block or a slot, and how tightly they bind. */
interface Written {
  readonly tokens: readonly TokenJson[];
  readonly prec: number;
}

const op = (text: string): TokenJson => ({ op: text });
const kw = (text: string): TokenJson => ({ kw: text });

/** `written` in parentheses when `needed`. */
function paren(written: Written, needed: boolean): readonly TokenJson[] {
  return needed ? [op('('), ...written.tokens, op(')')] : written.tokens;
}

/** `parts` with commas between them. */
function commaList(parts: readonly Written[]): TokenJson[] {
  const tokens: TokenJson[] = [];
  parts.forEach((part, index) => {
    if (index > 0) {
      tokens.push(op(','));
    }
    tokens.push(...part.tokens);
  });
  return tokens;
}

/** The tokens of the one-token blocks: what a slot of their value holds. */
function leafTokens(node: BdmBlock, def: BlockDefJson): TokenJson[] | null {
  const value = fieldOf(node, def, node.type === 'var.get' ? 'VAR' : 'VALUE');
  switch (node.type) {
    case 'math.number':
      return typeof value === 'string' ? [{ num: value }] : null;
    case 'text.literal':
      return typeof value === 'string' ? [{ str: value }] : null;
    case 'text.char':
      return typeof value === 'string' ? [{ chr: value }] : null;
    case 'logic.boolean':
      return value === 'true' || value === 'false' ? [{ kw: value }] : null;
    case 'var.get':
      return refOf(value) === null ? null : [{ ref: refOf(value) ?? '' }];
    default:
      return null;
  }
}

/** A field's value, or its catalog default when the node leaves it out. */
function fieldOf(node: BdmBlock, def: BlockDefJson, name: string): FieldValue | JsonValue {
  const fields = node.fields;
  if (fields !== undefined && Object.hasOwn(fields, name)) {
    return fields[name] ?? null;
  }
  return def.fields.find((field) => field.name === name)?.default ?? null;
}

/** The symbol a reference field holds, or null. */
function refOf(value: unknown): string | null {
  return typeof value === 'object' &&
    value !== null &&
    typeof (value as { ref?: unknown }).ref === 'string'
    ? (value as { ref: string }).ref
    : null;
}

/** An `extra` count, or its catalog default. */
function countOf(node: BdmBlock, def: BlockDefJson, name: string): number {
  const value = node.extra?.[name];
  if (typeof value === 'number') {
    return value;
  }
  const fallback = def.extra.find((key) => key.name === name)?.default;
  return typeof fallback === 'number' ? fallback : 0;
}

/** The value of input `name`: what the node holds, or the catalog default it leaves out. */
function inputOf(node: BdmBlock, def: BlockDefJson, name: string): InputValue | null {
  const inputs = node.inputs;
  if (inputs !== undefined && Object.hasOwn(inputs, name)) {
    return inputs[name] ?? null;
  }
  const input = valueInputDef(def, name);
  return input === null ? null : { expr: [...input.default] };
}

/**
 * Whether a block loses something when it becomes text (decision EXP-11): a comment, disabled or
 * collapsed, or a ⚙ setting other than its default.
 */
export function keepsSomething(node: BdmBlock, def: BlockDefJson): boolean {
  if (node.comment !== undefined || node.disabled === true || node.collapsed === true) {
    return true;
  }
  return def.fields.some(
    (field) =>
      field.popover !== undefined &&
      stableJson(fieldOf(node, def, field.name)) !== stableJson(field.default),
  );
}

/** Writes block subtrees as tokens (see the module comment). */
class Writer {
  private readonly context: MappingContext;

  constructor(context: MappingContext) {
    this.context = context;
  }

  /** The tokens of an input's value: its block's, or its slot's. */
  value(value: InputValue | null): Written | null {
    if (value === null) {
      return null;
    }
    if ('block' in value) {
      return this.block(value.block);
    }
    if (value.draft === true) {
      return null;
    }
    const tree = treeOf(value.expr, this.context);
    if (tree === null) {
      return null;
    }
    const { start, end } = unwrapped(value.expr, tree.start, tree.end);
    return { tokens: value.expr.slice(start, end), prec: precedenceOf(tree) };
  }

  /** The tokens of a block subtree, or null when it cannot be written without losing something. */
  block(node: BdmBlock): Written | null {
    const def = catalogBlock(node.type);
    if (def === undefined || keepsSomething(node, def)) {
      return null;
    }
    const leaf = leafTokens(node, def);
    if (leaf !== null) {
      return { tokens: leaf, prec: PREC.primary };
    }
    const input = (name: string): Written | null => this.value(inputOf(node, def, name));
    const field = (name: string): FieldValue | JsonValue => fieldOf(node, def, name);
    const option = (name: string): string => {
      const value = field(name);
      return typeof value === 'string' ? value : '';
    };
    switch (node.type) {
      case 'math.arithmetic':
        return this.binary(ARITHMETIC_OP[option('OP')], input('A'), input('B'));
      case 'math.compare':
        return this.binary(COMPARE_OP[option('OP')], input('A'), input('B'));
      case 'logic.operation':
        return this.chain(node, def, LOGIC_OP[option('OP')]);
      case 'text.join':
        return this.chain(node, def, '+');
      case 'logic.not': {
        const operand = input('A');
        return operand === null
          ? null
          : { tokens: [op('!'), ...paren(operand, operand.prec < PREC.unary)], prec: PREC.unary };
      }
      case 'logic.ternary':
        return this.ternary(input('COND'), input('THEN'), input('ELSE'));
      case 'coll.item':
        return this.item(refOf(field('LIST')), field('CHECKED') !== false, input('INDEX'));
      case 'text.letter':
        return this.postfix(input('TEXT'), 'at', [input('INDEX')]);
      case 'coll.length':
        return this.listMethod(refOf(field('LIST')), 'size');
      case 'coll.is_empty':
        return this.listMethod(refOf(field('LIST')), 'empty');
      case 'text.length':
        return this.postfix(input('TEXT'), 'length', []);
      case 'type.field':
        return this.field(input('OBJ'), refOf(field('MEMBER')));
      case 'math.convert':
        return this.convert(field('TO'), input('VALUE'));
      case 'coll.list_of':
        return this.list(node, def);
      case 'func.call':
        return this.call(node, def, refOf(field('FUNC')));
      default:
        return this.library(node, def);
    }
  }

  private binary(
    symbol: string | undefined,
    left: Written | null,
    right: Written | null,
  ): Written | null {
    const prec = symbol === undefined ? undefined : BINARY_PREC[symbol];
    if (symbol === undefined || prec === undefined || left === null || right === null) {
      return null;
    }
    return {
      tokens: [...paren(left, left.prec < prec), op(symbol), ...paren(right, right.prec <= prec)],
      prec,
    };
  }

  /**
   * A variadic block's parts with `symbol` between them. The first part is in parentheses when it
   * is a block of the same kind (a *join* in a *join*), so that *Expand* gives the two again.
   */
  private chain(node: BdmBlock, def: BlockDefJson, symbol: string | undefined): Written | null {
    const prec = symbol === undefined ? undefined : BINARY_PREC[symbol];
    if (symbol === undefined || prec === undefined) {
      return null;
    }
    const count = countOf(node, def, 'itemCount');
    const tokens: TokenJson[] = [];
    for (let index = 0; index < count; index += 1) {
      const value = inputOf(node, def, `ITEM${String(index)}`);
      const part = this.value(value);
      if (value === null || part === null) {
        return null;
      }
      if (index === 0) {
        const nested = part.prec === prec && this.sameKind(node, def, value);
        tokens.push(...paren(part, part.prec < prec || nested));
      } else {
        tokens.push(op(symbol), ...paren(part, part.prec <= prec));
      }
    }
    return { tokens, prec };
  }

  /** Whether an input's value is (or a slot expands to) a block of `node`'s kind and operator. */
  private sameKind(node: BdmBlock, def: BlockDefJson, value: InputValue): boolean {
    const canonical = canonicalValue(value, this.context);
    return (
      canonical !== null &&
      't' in canonical &&
      canonical.t === node.type &&
      stableJson(canonical.f['OP'] ?? null) === stableJson(fieldOf(node, def, 'OP'))
    );
  }

  private ternary(
    cond: Written | null,
    then: Written | null,
    otherwise: Written | null,
  ): Written | null {
    if (cond === null || then === null || otherwise === null) {
      return null;
    }
    return {
      tokens: [
        ...paren(cond, cond.prec <= PREC.cond),
        op('?'),
        ...then.tokens,
        op(':'),
        ...otherwise.tokens,
      ],
      prec: PREC.cond,
    };
  }

  private item(list: string | null, checked: boolean, index: Written | null): Written | null {
    if (list === null || index === null) {
      return null;
    }
    const tokens = checked
      ? [{ ref: list }, op('.'), kw('at'), op('('), ...index.tokens, op(')')]
      : [{ ref: list }, op('['), ...index.tokens, op(']')];
    return { tokens, prec: PREC.postfix };
  }

  /** `object.name(args)`. */
  private postfix(
    object: Written | null,
    name: string,
    args: readonly (Written | null)[],
  ): Written | null {
    if (object === null || args.some((arg) => arg === null)) {
      return null;
    }
    return {
      tokens: [
        ...paren(object, object.prec < PREC.postfix),
        op('.'),
        kw(name),
        op('('),
        ...commaList(args.filter((arg): arg is Written => arg !== null)),
        op(')'),
      ],
      prec: PREC.postfix,
    };
  }

  private listMethod(list: string | null, name: string): Written | null {
    return list === null
      ? null
      : {
          tokens: [{ ref: list }, op('.'), kw(name), op('('), op(')')],
          prec: PREC.postfix,
        };
  }

  private field(object: Written | null, member: string | null): Written | null {
    if (object === null || member === null) {
      return null;
    }
    return {
      tokens: [...paren(object, object.prec < PREC.postfix), op('.'), { ref: member }],
      prec: PREC.postfix,
    };
  }

  private convert(to: unknown, value: Written | null): Written | null {
    if (typeof to !== 'string' || !CAST_TYPES.has(to) || value === null) {
      return null;
    }
    return {
      tokens: [kw('static_cast'), op('<'), kw(to), op('>'), op('('), ...value.tokens, op(')')],
      prec: PREC.postfix,
    };
  }

  /** The parts of a repeated input (`ITEM0`, …, or `ARG0`, …), as many as the count says. */
  private parts(node: BdmBlock, def: BlockDefJson, input: string, count: string): Written[] | null {
    const parts: Written[] = [];
    for (let index = 0; index < countOf(node, def, count); index += 1) {
      const part = this.value(inputOf(node, def, `${input}${String(index)}`));
      if (part === null) {
        return null;
      }
      parts.push(part);
    }
    return parts;
  }

  private list(node: BdmBlock, def: BlockDefJson): Written | null {
    const parts = this.parts(node, def, 'ITEM', 'itemCount');
    return parts === null
      ? null
      : { tokens: [op('{'), ...commaList(parts), op('}')], prec: PREC.primary };
  }

  private call(node: BdmBlock, def: BlockDefJson, func: string | null): Written | null {
    const parts = this.parts(node, def, 'ARG', 'argCount');
    return func === null || parts === null
      ? null
      : { tokens: [{ ref: func }, op('('), ...commaList(parts), op(')')], prec: PREC.postfix };
  }

  private library(node: BdmBlock, def: BlockDefJson): Written | null {
    const names = LIBRARY_INPUTS[node.type];
    if (names === undefined) {
      return null;
    }
    const option = fieldOf(node, def, 'FN');
    const to = fieldOf(node, def, 'TO');
    const entry = LIBRARY_FUNCTIONS.find(
      (candidate) =>
        candidate.block === node.type &&
        (candidate.option === undefined || candidate.option === option) &&
        (TO_NUMBER[candidate.name] === undefined || TO_NUMBER[candidate.name] === to),
    );
    const parts: Written[] = [];
    for (const name of names) {
      const part = this.value(inputOf(node, def, name));
      if (part === null) {
        return null;
      }
      parts.push(part);
    }
    return entry === undefined
      ? null
      : { tokens: [kw(entry.name), op('('), ...commaList(parts), op(')')], prec: PREC.postfix };
  }
}

// ---------------------------------------------------------------------------------------------
// Comparing what a subtree and its text say

/**
 * An expression as the mapping sees it, to compare a block subtree with the tokens written for it:
 * a slot or a one-token block is `{e: tokens}` (a slot after *Expand*'s reading of it), any other
 * block `{t: type, f: fields, x: counts, i: inputs}` with every default filled in. IDs and whether
 * an input was left out are not part of it.
 */
type Canonical = { readonly e: readonly TokenJson[] } | CanonicalBlock;

interface CanonicalBlock {
  readonly t: string;
  readonly f: Readonly<Record<string, unknown>>;
  readonly x: Readonly<Record<string, unknown>>;
  readonly i: Readonly<Record<string, Canonical>>;
}

/** The canonical form of a slot's tokens: what *Expand* makes of them. */
function canonicalTokens(tokens: readonly TokenJson[], context: MappingContext): Canonical | null {
  const tree = treeOf(tokens, context);
  if (tree === null) {
    return null;
  }
  const value = new Planner(tokens, context, () => '').value(tree);
  return 'expr' in value ? { e: value.expr } : canonicalBlock(value.block, context);
}

/** The canonical form of an input's value. */
function canonicalValue(value: InputValue, context: MappingContext): Canonical | null {
  if ('block' in value) {
    return canonicalBlock(value.block, context);
  }
  return value.draft === true ? null : canonicalTokens(value.expr, context);
}

/** The fields and counts of a block with every default filled in. */
function ownParts(
  node: BdmBlock,
  def: BlockDefJson,
): { fields: Record<string, unknown>; extra: Record<string, number> } {
  const fields: Record<string, unknown> = {};
  for (const field of def.fields) {
    fields[field.name] = fieldOf(node, def, field.name);
  }
  const extra: Record<string, number> = {};
  for (const key of def.extra) {
    if (key.kind === 'count') {
      extra[key.name] = countOf(node, def, key.name);
    }
  }
  return { fields, extra };
}

/** The canonical form of a block subtree; a one-token block reads as its tokens. */
function canonicalBlock(node: BdmBlock, context: MappingContext): Canonical | null {
  const def = catalogBlock(node.type);
  if (def === undefined) {
    return null;
  }
  const leaf = leafTokens(node, def);
  if (leaf !== null) {
    return { e: leaf };
  }
  const { fields, extra } = ownParts(node, def);
  const inputs: Record<string, Canonical> = {};
  for (const { name } of valueInputs(def, extra)) {
    const value = inputOf(node, def, name);
    const canonical = value === null ? null : canonicalValue(value, context);
    if (canonical === null) {
      return null;
    }
    inputs[name] = canonical;
  }
  return { t: node.type, f: fields, x: extra, i: inputs };
}

/**
 * The tokens *Collapse to text* writes for a block subtree (as the project stores it), or null when
 * it is not offered: a block outside the table or one that would lose something, a slot that is a
 * draft or does not parse, more than 512 tokens, or tokens whose *Expand* would say something else
 * than the subtree (see the module comment).
 */
export function collapseTokens(node: BdmBlock, context: MappingContext): TokenJson[] | null {
  const written = new Writer(context).block(node);
  if (written === null || written.tokens.length > MAX_EXPR_TOKENS) {
    return null;
  }
  const before = canonicalBlock(node, context);
  const after = canonicalTokens(written.tokens, context);
  if (before === null || after === null || stableJson(before) !== stableJson(after)) {
    return null;
  }
  return [...written.tokens];
}

/**
 * The structure of a block subtree as *Collapse* then *Expand* should keep it: types, fields and
 * counts with their defaults filled in, and each input's block or slot tokens, without IDs (for
 * tests).
 */
export function structureOf(node: BdmBlock): unknown {
  const def = catalogBlock(node.type);
  if (def === undefined) {
    return { type: node.type };
  }
  const { fields, extra } = ownParts(node, def);
  const inputs: Record<string, unknown> = {};
  for (const { name } of valueInputs(def, extra)) {
    const value = inputOf(node, def, name);
    inputs[name] =
      value === null ? null : 'block' in value ? structureOf(value.block) : { expr: value.expr };
  }
  return { type: node.type, fields, extra, inputs };
}
