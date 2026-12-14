/**
 * The clipboard benchmarks' document (clipboard.bench.e2e.ts, docs/plans/m3-contracts/worker.md
 * §9): 1,000 blocks in one module, whose last statement in `main` is a 20-block stack that is
 * copied, pasted and duplicated.
 *
 * Shape: the generated document of bench/document.ts at 980 blocks (`program.main`, `b0`, with
 * 122 units of 8 blocks and 3 fillers), then, at the end of `main`, the stack: an `if` (`c0`)
 * whose body changes and prints the variables of the first five units, so that a paste binds
 * outside references again among the symbols visible at its target:
 *
 * ```text
 * if (value_0 % 2 == 0) {
 *   value_k += 1;  print "clip k: ", value_k + 1;   for k = 0 … 3 (4 blocks each)
 *   value_4 += 1;  print "clip 4: ", value_4;        (3 blocks)
 * }
 * ```
 *
 * Its blocks are the units' kinds only, which every block catalog since 1.0.0 reads the same way
 * (bench/document.ts). Its block IDs are `c<n>` in document order; it declares no symbol, so a
 * pasted copy adds no declaration. The text `clip 0: ` is in the C++ once per copy of the stack.
 */
import { writeFileSync } from 'node:fs';
import path from 'node:path';

import { generateDocument, type Json, MAIN_ID } from './document';

/** The document's size in all. */
export const CLIPBOARD_BLOCKS = 1_000;

/** The blocks of the stack that is copied, pasted and duplicated. */
export const STACK_BLOCKS = 20;

/** The stack's `if`, the block the benchmarks select. */
export const STACK_ID = 'c0';

/** The stack's block type. */
export const STACK_TYPE = 'control.if';

/** Text the C++ has once per copy of the stack. */
export const STACK_MARKER = 'clip 0: ';

/** The units whose variables the stack changes and prints (bench/document.ts `s_value_<u>`). */
const STACK_UNITS = 5;

/** Hands out the stack's block IDs in document order. */
class StackIds {
  #next = 0;

  next(): string {
    const id = `c${String(this.#next)}`;
    this.#next += 1;
    return id;
  }
}

function num(value: number): Json {
  return { expr: [{ num: String(value) }] };
}

function get(ids: StackIds, unit: number): Json {
  return {
    id: ids.next(),
    type: 'var.get',
    v: 1,
    fields: { VAR: { ref: `s_value_${String(unit)}` } },
  };
}

/** `value_<unit> += 1` (1 block). */
function change(ids: StackIds, unit: number): Json {
  return {
    id: ids.next(),
    type: 'var.change',
    v: 1,
    fields: { VAR: { ref: `s_value_${String(unit)}` } },
    inputs: { BY: num(1) },
  };
}

/** `print "clip <unit>: ", <value>` with `value` the block after the text (1 block and it). */
function report(id: string, unit: number, value: Json): Json {
  return {
    id,
    type: 'io.print',
    v: 1,
    extra: { itemCount: 2 },
    fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
    inputs: { ITEM0: { expr: [{ str: `clip ${String(unit)}: ` }] }, ITEM1: { block: value } },
  };
}

/** The stack (see the module comment). */
export function generateStack(): Json {
  const ids = new StackIds();
  const ifId = ids.next();
  const body: Json[] = [];
  for (let unit = 0; unit < STACK_UNITS; unit += 1) {
    body.push(change(ids, unit));
    const printId = ids.next();
    if (unit < STACK_UNITS - 1) {
      const sumId = ids.next();
      const sum: Json = {
        id: sumId,
        type: 'math.arithmetic',
        v: 1,
        fields: { OP: 'add' },
        inputs: { A: { block: get(ids, unit) }, B: num(1) },
      };
      body.push(report(printId, unit, sum));
    } else {
      body.push(report(printId, unit, get(ids, unit)));
    }
  }
  return {
    id: ifId,
    type: STACK_TYPE,
    v: 1,
    extra: { elseIfCount: 0, hasElse: false },
    inputs: {
      COND0: {
        expr: [{ ref: 's_value_0' }, { op: '%' }, { num: '2' }, { op: '==' }, { num: '0' }],
      },
    },
    statements: { DO0: body },
  };
}

/** `value` as a JSON object; throws, naming `what`, when it is not one. */
function asObject(value: Json | undefined, what: string): Readonly<Record<string, Json>> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error(`The generated document has no ${what}`);
  }
  return value as Readonly<Record<string, Json>>;
}

/** `value` as a JSON array; throws, naming `what`, when it is not one. */
function asList(value: Json | undefined, what: string): readonly Json[] {
  if (!Array.isArray(value)) {
    throw new Error(`The generated document has no ${what}`);
  }
  return value as readonly Json[];
}

/** The clipboard benchmarks' document (see the module comment). */
export function generateClipboardDocument(): Json {
  const base = generateDocument({ blocks: CLIPBOARD_BLOCKS - STACK_BLOCKS, dragHandle: false });
  const module = asList(asObject(base, 'top level')['modules'], 'modules')[0];
  const workspace = asObject(asObject(module, 'module')['workspace'], 'workspace');
  const main = asObject(asList(workspace['blocks'], 'blocks')[0], 'main');
  if (main['id'] !== MAIN_ID) {
    throw new Error(`The generated document's first block is not main (${MAIN_ID})`);
  }
  const body = asList(asObject(main['statements'], "main's statements")['BODY'], "main's body");
  // The generator makes its objects afresh on each call: extend main's body in place.
  (body as Json[]).push(generateStack());
  return base;
}

/**
 * Writes the clipboard benchmarks' document as a project file in `folder` and returns its path
 * (`bench-clipboard-1000.b2c`). The app opens it through the scripted open dialog.
 */
export function writeClipboardProject(folder: string): string {
  const file = path.join(folder, `bench-clipboard-${String(CLIPBOARD_BLOCKS)}.b2c`);
  writeFileSync(file, `${JSON.stringify(generateClipboardDocument(), null, 2)}\n`);
  return file;
}
