/**
 * The statements Quick Insert reads as blocks (docs/spec/03-block-language.md §3.14,
 * docs/plans/m3-contracts/expr-slots.md §2.4): a typed line is lexed into a slot's tokens with
 * blockly-ext's lexer in its `line` mode, with the symbols visible where the block goes, and the
 * compiler core reads the tokens with the slot parser (`CoreWasm.quickLine`): the block the line
 * gives, its fields, and each slot as a range of the tokens, or why it gives none, in the slots'
 * words. Every expression of a line is a slot as the lexer made it, and nothing typed is kept as
 * code: the block is the catalog's, built from its toolbox preset.
 *
 * What the core cannot know, the editor checks here: that a reference names the right kind of
 * symbol (a variable to set, a function to call, a struct or enum as a type), that the editor's
 * mode offers the block and its options (*change*'s bitwise forms need *Show advanced blocks*), and
 * that a repeated input holds no more than the catalog allows. `x += "!"` on a text variable is
 * *change … add to the end*, as C++'s `+=` on a `std::string`. Pure: no Blockly, no services.
 */
import type {
  QuickLine,
  QuickLineRequest,
  QuickLineStmt,
  SymbolInfo,
  TokenJson,
} from '@blocks2cpp/b2c-core-wasm';
import {
  ambiguousNameMessage,
  catalogBlock,
  lexSlot,
  MAX_LINE_CHARS,
  type LexScope,
} from '@blocks2cpp/blockly-ext';

import { blockGate, gateText, optionGate, typeGate, type EditorMode } from '../gating';
import { displayName } from '../toolbox/contents';
import { presetBlock, type B2cBlockInfo, type PresetFieldValue } from '../toolbox/presets';

export { MAX_LINE_CHARS };

/** What is visible where the block goes, and the editor's mode (`null`: everything offered). */
export interface LineScope extends Omit<LexScope, 'symbols'> {
  /** The symbols visible where the block goes. */
  readonly symbols: readonly SymbolInfo[];
  readonly mode: EditorMode | null;
}

/** The core's `quickLine`, or `null` while no core is running or when it fails. */
export type ReadLine = (request: QuickLineRequest) => QuickLine | null;

/** What a line reads as: a block to insert, or why it gives none. */
export type LineAnswer =
  | {
      readonly ok: true;
      /** The toolbox item of the block. */
      readonly item: B2cBlockInfo;
      /** What the block is, for the result's text: `create total`, `print`. */
      readonly title: string;
      /** The statement input the keyboard cursor goes into once it is inserted, if any. */
      readonly body: string | null;
    }
  | {
      readonly ok: false;
      readonly message: string;
      /** The characters of the line the message is about (`[start, end)`, maybe empty). */
      readonly span: readonly [number, number];
    };

/** The kinds of symbol a block can set or change, or whose collection it uses. */
const VALUE_KINDS: ReadonlySet<SymbolInfo['kind']> = new Set([
  'variable',
  'parameter',
  'loopVariable',
  'global',
]);

/** How a message names a kind of symbol. */
const KIND_NAMES: Readonly<Record<SymbolInfo['kind'], string>> = {
  variable: 'a variable',
  parameter: 'a parameter',
  loopVariable: 'a loop variable',
  global: 'a global variable',
  function: 'a function',
  struct: 'a struct',
  enum: 'an enum',
  enumerator: 'an enum value',
  field: 'a field',
  namespace: 'a namespace',
};

/** The statement input of each block the keyboard cursor goes into. */
const BODIES: Readonly<Record<string, string>> = {
  'control.if': 'DO0',
  'control.while': 'BODY',
  'control.repeat': 'BODY',
  'control.for_range': 'BODY',
  'coll.for_each': 'BODY',
  'coll.for_each_pair': 'BODY',
};

/** What kind of symbol each reference field names: values, a function, a field. */
function refKinds(field: string): ReadonlySet<SymbolInfo['kind']> {
  switch (field) {
    case 'FUNC':
      return new Set(['function']);
    case 'MEMBER':
      return new Set(['field']);
    default:
      return VALUE_KINDS;
  }
}

/** The word for what a reference field needs, in a message. */
function needed(field: string): string {
  switch (field) {
    case 'FUNC':
      return 'a function';
    case 'MEMBER':
      return 'a field';
    default:
      return 'a variable';
  }
}

/** The symbol IDs a type term names (`{"ref": id}` anywhere in it). */
function typeRefs(term: string): string[] {
  if (!term.startsWith('{')) {
    return [];
  }
  let value: unknown;
  try {
    value = JSON.parse(term);
  } catch {
    return [];
  }
  const found: string[] = [];
  const stack: unknown[] = [value];
  while (stack.length > 0) {
    const next = stack.pop();
    if (Array.isArray(next)) {
      stack.push(...(next as unknown[]));
    } else if (typeof next === 'object' && next !== null) {
      for (const [key, inner] of Object.entries(next)) {
        if (key === 'ref' && typeof inner === 'string') {
          found.push(inner);
        } else {
          stack.push(inner);
        }
      }
    }
  }
  return found;
}

/** The title of the block a statement gives, naming its symbols. */
function titleOf(stmt: QuickLineStmt, nameAt: (field: string) => string): string {
  const declared = (field: string) => displayName(stmt.declare?.[field] ?? '');
  switch (stmt.block) {
    case 'var.declare':
      return `create ${declared('NAME')}`;
    case 'var.set':
      return `set ${nameAt('VAR')}`;
    case 'type.set_field':
      return `set ${nameAt('MEMBER')} of ${nameAt('VAR')}`;
    case 'coll.set_item':
      return `set item of ${nameAt('LIST')}`;
    case 'var.change':
      return `change ${nameAt('VAR')}`;
    case 'io.print':
      return 'print';
    case 'control.if':
      return 'if';
    case 'control.while':
      return 'repeat while';
    case 'control.repeat':
      return 'repeat';
    case 'control.for_range':
      return `for ${declared('VAR')}`;
    case 'coll.for_each':
      return `for each ${declared('ITEM')}`;
    case 'coll.for_each_pair':
      return `for each key ${declared('KEY')} value ${declared('VALUE')}`;
    case 'func.return':
      return 'return';
    case 'control.break':
      return 'leave loop';
    case 'control.continue':
      return 'skip to next round';
    case 'func.call_stmt':
      return `call ${nameAt('FUNC')}`;
    case 'coll.add':
      return `add to ${nameAt('LIST')}`;
    case 'coll.clear':
      return `clear ${nameAt('LIST')}`;
    case 'coll.remove_at':
      return `remove item from ${nameAt('LIST')}`;
    case 'coll.remove_value':
      return `remove from ${nameAt('LIST')}`;
    case 'coll.remove_next':
      return `remove next from ${nameAt('LIST')}`;
    case 'coll.sort':
      return `sort ${nameAt('LIST')}`;
    default:
      return stmt.block;
  }
}

/** The characters of tokens `start` to `end` of a lexed line (an empty span before `start`). */
function spanOf(
  spans: readonly (readonly [number, number])[],
  start: number,
  end: number,
  length: number,
): readonly [number, number] {
  const first = spans[start];
  const last = spans[end - 1];
  if (end > start && first !== undefined && last !== undefined) {
    return [first[0], last[1]];
  }
  const at = first?.[0] ?? length;
  return [at, at];
}

/**
 * What `text` reads as (see the module comment), or `null` when there is nothing to say: an empty
 * line, or no core to read it.
 */
export function readLine(text: string, scope: LineScope, read: ReadLine): LineAnswer | null {
  if (text.trim() === '') {
    return null;
  }
  if (text.length > MAX_LINE_CHARS) {
    return {
      ok: false,
      message: `Quick Insert reads a line of up to ${String(MAX_LINE_CHARS)} characters.`,
      span: [MAX_LINE_CHARS, text.length],
    };
  }
  const lexed = lexSlot(text, scope, 'line');
  const byId = new Map<string, SymbolInfo>();
  for (const symbol of scope.symbols) {
    if (!byId.has(symbol.id)) {
      byId.set(symbol.id, symbol);
    }
  }
  const names = lexed.tokens.flatMap((token) =>
    'ref' in token ? [byId.get(token.ref)?.name ?? null] : [],
  );
  const answer = read({ tokens: lexed.tokens, names, std: scope.stdVisible });
  if (answer === null) {
    return null;
  }
  const refused = (message: string, start = 0, end = lexed.tokens.length): LineAnswer => ({
    ok: false,
    message,
    span: spanOf(lexed.spans, start, end, text.length),
  });
  if (!answer.ok) {
    // A name that several entities share is `text` to the core: say why, as a slot does (B2C-E0216).
    const shared = lexed.ambiguous?.find(
      (name) => name.index === answer.start && answer.end === answer.start + 1,
    );
    const message =
      shared === undefined
        ? answer.message
        : ambiguousNameMessage(
            shared.name,
            shared.candidates.map((candidate) => candidate.spelling),
          );
    return refused(message, answer.start, answer.end);
  }
  return checked(answer.stmt, lexed.tokens, byId, scope.mode, refused);
}

/** The block of a statement the core read, once the editor's checks hold (see the module comment). */
function checked(
  stmt: QuickLineStmt,
  tokens: readonly TokenJson[],
  byId: ReadonlyMap<string, SymbolInfo>,
  mode: EditorMode | null,
  refused: (message: string, start?: number, end?: number) => LineAnswer,
): LineAnswer {
  const def = catalogBlock(stmt.block);
  if (def === undefined) {
    return refused('No block reads this line.');
  }
  const fields: Record<string, PresetFieldValue> = { ...stmt.fields };
  const symbolOf = new Map<string, SymbolInfo>();
  for (const [field, at] of Object.entries(stmt.refs ?? {})) {
    const token = tokens[at];
    const symbol = token !== undefined && 'ref' in token ? byId.get(token.ref) : undefined;
    if (token === undefined || !('ref' in token) || symbol === undefined) {
      return refused('This line names a symbol the editor does not know.', at, at + 1);
    }
    if (!refKinds(field).has(symbol.kind)) {
      return refused(
        `\`${displayName(symbol.name)}\` is ${KIND_NAMES[symbol.kind]}, not ${needed(field)}.`,
        at,
        at + 1,
      );
    }
    symbolOf.set(field, symbol);
    fields[field] = { ref: symbol.id };
  }
  for (const field of def.fields) {
    const value = stmt.fields?.[field.name];
    if (typeof value !== 'string') {
      continue;
    }
    if (field.kind === 'type') {
      for (const id of typeRefs(value)) {
        const symbol = byId.get(id);
        if (symbol?.kind !== 'struct' && symbol?.kind !== 'enum') {
          const what = symbol === undefined ? 'a symbol' : KIND_NAMES[symbol.kind];
          const name = symbol === undefined ? 'This name' : `\`${displayName(symbol.name)}\``;
          return refused(`${name} is ${what}, not a type.`);
        }
      }
      const gate = mode === null ? null : gateText(typeGate(value, mode));
      if (gate !== null) {
        return refused(gate);
      }
    }
  }
  // `s += "!"` on text adds to the end, as C++'s `+=` does on a `std::string`.
  if (
    stmt.block === 'var.change' &&
    fields['OP'] === 'add' &&
    symbolOf.get('VAR')?.type === 'std::string'
  ) {
    fields['OP'] = 'append';
  }
  if (mode !== null) {
    const block = gateText(blockGate(stmt.block, mode));
    if (block !== null) {
      return refused(block);
    }
    for (const field of def.fields) {
      const value = fields[field.name];
      if (field.kind === 'dropdown' && typeof value === 'string') {
        const option = gateText(optionGate(stmt.block, field.name, value, mode));
        if (option !== null) {
          return refused(option);
        }
      }
    }
  }
  for (const key of def.extra) {
    const count = stmt.extra?.[key.name];
    if (key.kind === 'count' && count !== undefined && key.max !== null && count > key.max) {
      return refused(
        `This block takes at most ${String(key.max)} of them: split the line into several.`,
      );
    }
  }
  const inputs: Record<string, TokenJson[]> = {};
  for (const [input, [start, end]] of Object.entries(stmt.slots ?? {})) {
    inputs[input] = tokens.slice(start, end);
  }
  const fn = symbolOf.get('FUNC');
  const labels =
    fn?.kind === 'function'
      ? fn.params.map((id) => {
          const param = byId.get(id);
          return param === undefined ? '' : `${displayName(param.name)}:`;
        })
      : [];
  let item: B2cBlockInfo;
  try {
    item = presetBlock(
      stmt.block,
      {
        fields,
        ...(stmt.declare === undefined ? {} : { declare: stmt.declare }),
        inputs,
        ...(stmt.extra === undefined ? {} : { extra: stmt.extra }),
      },
      labels.some((label) => label !== '') ? labels : undefined,
    );
  } catch {
    return refused('No block reads this line.');
  }
  const nameAt = (field: string) => displayName(symbolOf.get(field)?.name ?? '');
  return { ok: true, item, title: titleOf(stmt, nameAt), body: BODIES[stmt.block] ?? null };
}

/**
 * Whether typed text looks like a statement rather than a search, so that Quick Insert says why it
 * gives no block: it has an operator of a statement (`=`, `;`, `<<`, `++`, brackets), or it starts
 * with a statement's word and goes on.
 */
export function looksLikeStatement(text: string): boolean {
  return (
    /[=;{}()[\]<>]|\+\+|--/u.test(text) ||
    /^\s*(?:if|while|for|repeat|return|print|break|continue|cout|std::\w+|const|auto|int|double|bool|char|string)\s+\S/u.test(
      text,
    )
  );
}
