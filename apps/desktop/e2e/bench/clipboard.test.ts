/**
 * The clipboard benchmarks' own logic, without the app: their document (clipboard-document.ts)
 * and their metrics and checks (clipboard-metrics.ts).
 */
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import {
  CLIPBOARD_BLOCKS,
  generateClipboardDocument,
  generateStack,
  STACK_BLOCKS,
  STACK_ID,
  STACK_MARKER,
  STACK_TYPE,
  writeClipboardProject,
} from './clipboard-document';
import {
  budgetNote,
  CLIPBOARD_ACTIONS,
  CLIPBOARD_BUDGET_MS,
  clipboardMetric,
  clipboardMetricName,
  occurrences,
  pastedCopyId,
  requireWorkerPreview,
  WARM_UP_ACTIONS,
} from './clipboard-metrics';
import { countBlocks, generateDocument, type Json, MAIN_ID } from './document';
import { checkMetric } from './results';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

/** A property of a JSON object, or `undefined`. */
function at(value: Json | undefined, ...keys: (string | number)[]): Json | undefined {
  let current: Json | undefined = value;
  for (const key of keys) {
    if (typeof current !== 'object' || current === null) {
      return undefined;
    }
    current = (current as Record<string | number, Json | undefined>)[key];
  }
  return current;
}

/** Every block ID and every symbol reference of a JSON value, at any depth. */
function walk(value: Json | undefined, ids: string[] = [], refs: string[] = []) {
  if (Array.isArray(value)) {
    for (const item of value as readonly Json[]) {
      walk(item, ids, refs);
    }
  } else if (typeof value === 'object' && value !== null) {
    const record = value as Readonly<Record<string, Json>>;
    if (typeof record['id'] === 'string' && typeof record['type'] === 'string') {
      ids.push(record['id']);
    }
    if (typeof record['ref'] === 'string') {
      refs.push(record['ref']);
    }
    for (const item of Object.values(record)) {
      walk(item, ids, refs);
    }
  }
  return { ids, refs };
}

/** `main`'s body of a document. */
function mainBody(doc: Json): readonly Json[] {
  return at(doc, 'modules', 0, 'workspace', 'blocks', 0, 'statements', 'BODY') as readonly Json[];
}

/** The document after a paste: a copy of the stack with fresh IDs right after it. */
function pastedText(copyId = 'pasted0'): string {
  const doc = generateClipboardDocument();
  const stack = JSON.parse(JSON.stringify(generateStack())) as Record<string, Json>;
  const renamed = JSON.parse(
    JSON.stringify(stack).replace(/"id":"c(\d+)"/g, (_, n: string) => `"id":"p${n}"`),
  ) as Record<string, Json>;
  renamed['id'] = copyId;
  (mainBody(doc) as Json[]).push(renamed);
  return JSON.stringify(doc);
}

describe('the clipboard document', () => {
  it('has 1,000 blocks, the last statement of main being the 20-block stack', () => {
    const doc = generateClipboardDocument();
    expect(countBlocks(doc)).toBe(CLIPBOARD_BLOCKS);
    expect(at(doc, 'modules', 0, 'workspace', 'blocks', 0, 'id')).toBe(MAIN_ID);
    const body = mainBody(doc);
    const stack = body[body.length - 1];
    expect(at(stack, 'id')).toBe(STACK_ID);
    expect(at(stack, 'type')).toBe(STACK_TYPE);
    expect(walk(stack).ids).toHaveLength(STACK_BLOCKS);
  });

  it('is the generated document with the stack added, and unique block IDs', () => {
    const doc = generateClipboardDocument();
    const base = generateDocument({ blocks: CLIPBOARD_BLOCKS - STACK_BLOCKS, dragHandle: false });
    (mainBody(base) as Json[]).push(generateStack());
    expect(doc).toEqual(base);
    const ids = walk(doc).ids;
    expect(new Set(ids).size).toBe(ids.length);
  });

  it('refers only to variables the generated units declare, and declares none', () => {
    const stack = generateStack();
    const refs = new Set(walk(stack).refs);
    expect([...refs].sort()).toEqual([
      's_value_0',
      's_value_1',
      's_value_2',
      's_value_3',
      's_value_4',
    ]);
    expect(JSON.stringify(stack)).not.toContain('"sym"');
    expect(JSON.stringify(stack)).toContain(JSON.stringify(STACK_MARKER));
  });

  it('is written as a project file', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'b2c-clipboard-doc-'));
    folders.push(folder);
    const file = writeClipboardProject(folder);
    expect(path.basename(file)).toBe('bench-clipboard-1000.b2c');
    expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual(generateClipboardDocument());
  });
});

describe('the clipboard metrics', () => {
  it('are named after their action, and drop the warm-up', () => {
    expect(CLIPBOARD_ACTIONS.map(({ action }) => clipboardMetricName(action))).toEqual([
      'webview.copy-1000.max-task',
      'webview.paste-1000.max-task',
      'webview.duplicate-1000.max-task',
    ]);
    const longest = [500, ...Array.from({ length: 10 }, (_, index) => 40 + index)];
    const metric = clipboardMetric('paste', longest);
    expect(metric.name).toBe('webview.paste-1000.max-task');
    expect(metric.gate).toBe(false);
    expect(metric.statistic).toBeUndefined();
    expect(metric.samples).toEqual(longest.slice(WARM_UP_ACTIONS));
    expect(metric.description).toContain('100 ms');
    expect(() => {
      checkMetric(metric);
    }).not.toThrow();
    expect(() => clipboardMetric('copy', [12])).toThrow('only warms up');
  });

  it('say how a median compares with N12', () => {
    expect(budgetNote(CLIPBOARD_BUDGET_MS)).toBe("within N12's 100 ms");
    expect(budgetNote(100.5)).toBe("over N12's 100 ms");
  });

  it('count a text in the C++', () => {
    expect(occurrences('"clip 0: " … "clip 0: "', STACK_MARKER)).toBe(2);
    expect(occurrences('nothing', STACK_MARKER)).toBe(0);
    expect(occurrences('aaaa', 'aa')).toBe(2);
    expect(() => occurrences('x', '')).toThrow('empty');
  });

  it('need the preview applied by the worker', () => {
    expect(() => {
      requireWorkerPreview({ 'b2c:preview': 30, 'b2c:preview:receive': 2 }, 'Ctrl+V');
    }).not.toThrow();
    expect(() => {
      requireWorkerPreview({ 'b2c:select': 3 }, 'Ctrl+V');
    }).toThrow('settled before the preview of Ctrl+V');
    expect(() => {
      requireWorkerPreview({ 'b2c:preview': 30, 'b2c:preview:update': 25 }, 'Ctrl+V');
    }).toThrow('main thread');
  });

  it('find the copy right after the stack', () => {
    expect(pastedCopyId(pastedText('pasted0'), 'Ctrl+V')).toBe('pasted0');
    expect(() => pastedCopyId(JSON.stringify(generateClipboardDocument()), 'Ctrl+V')).toThrow(
      'no copy of block c0',
    );
    expect(() => pastedCopyId(pastedText(STACK_ID), 'Ctrl+V')).toThrow('no copy of block c0');
    const short = JSON.parse(pastedText()) as Json;
    const body = mainBody(short) as Json[];
    const copy = body[body.length - 1] as Record<string, Json>;
    copy['statements'] = { DO0: [] };
    expect(() => pastedCopyId(JSON.stringify(short), 'Ctrl+V')).toThrow('blocks, not 1020');
    expect(() => pastedCopyId('{"modules":[]}', 'Ctrl+V')).toThrow('no main body');
  });
});
