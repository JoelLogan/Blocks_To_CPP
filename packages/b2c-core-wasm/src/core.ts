/**
 * Wraps the raw glue functions of one WebAssembly instance as a `CoreWasm`: JSON in and out,
 * error envelopes turned into `CoreError`, traps into `CoreTrap`.
 */

import type { SymbolInfo } from '@blocks2cpp/ipc-types';

import type { Glue } from '#glue';

import type {
  CanonicalResult,
  ClipboardMakeResult,
  ConversionRow,
  CoreVersion,
  CoreWasm,
  LoadResult,
  PastePrepareResult,
  PreviewOptions,
  QuickLine,
  SlotParse,
  UpdateResult,
} from './api';
import { CoreError, type CoreErrorKind, CoreTrap } from './errors';

/**
 * The largest project the loader accepts, in bytes (05 §5.6, `b2c_model::limits::MAX_FILE_BYTES`).
 * Larger input is cut to one byte over the limit before it enters the WebAssembly memory, so the
 * loader still reports it (`B2C-E0101`) while the instance's memory stays bounded. Clipboard
 * payloads have the same limit, and every other text argument is bounded the same way (the core
 * applies its own, smaller limits to them).
 */
export const MAX_DOCUMENT_BYTES = 32 * 1024 * 1024;

/** The glue functions a core needs (everything but `init`). */
export type GlueFunctions = Omit<Glue, 'init'>;

/**
 * The calls whose answer the preview worker (ADR-0016) posts as the core's text, unparsed, for the
 * page to parse once with {@link parseUpdate} and {@link parseVersion}. They bound their arguments
 * and turn a trap into `CoreTrap` exactly as the `CoreWasm` methods of the same name do.
 */
export interface RawCore {
  /** `version()`'s JSON text. */
  version(): string;
  /**
   * `update()`'s JSON text: a result or an error envelope. `optionsJson` goes to the core as it is
   * (bounded), and the core refuses options it does not know; see {@link previewOptionsJson}.
   */
  update(documentJson: string, optionsJson: string): string;
  /**
   * `scope_index()`'s JSON text: the scope index of the last update whose document loaded, or
   * `null` (docs/plans/m3-contracts/worker.md §4; parsed with `ScopeIndex.parse`).
   */
  scopeIndex(): string;
}

/** A core and the state the loader needs to know about it. */
export interface CoreHandle {
  readonly core: CoreWasm;
  /** The same instance's calls that answer with the core's text. */
  readonly raw: RawCore;
  /** Whether the instance has stopped; a stopped instance is never called again. */
  readonly trapped: boolean;
  /**
   * The size of the instance's linear memory in bytes, or `null` when it is not known (a core
   * made from glue functions alone). It starts at the module's initial size and grows with the
   * largest document the instance handled (ADR-0016; the E2E hook `coreMemory()` reports it).
   */
  memoryBytes(): number | null;
}

/** The linear memory of an instance, as the glue's `init` returns it in the instance's exports. */
export interface CoreMemory {
  readonly buffer: { readonly byteLength: number };
}

/** The memory of each core made with one, for {@link coreMemoryBytes}. */
const memories = new WeakMap<CoreWasm, CoreMemory>();

/**
 * The size of a core's linear memory in bytes, or `null` for a core whose memory is not known
 * (one not made by this package's loader). The end-to-end hook `coreMemory()` reports it for the
 * main thread's instance (ADR-0016).
 */
export function coreMemoryBytes(core: CoreWasm): number | null {
  return memories.get(core)?.buffer.byteLength ?? null;
}

const KINDS_FROM_CORE: readonly CoreErrorKind[] = [
  'invalidOptions',
  'invalidArguments',
  'encode',
  'internal',
];

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Parses a response, or throws `CoreError` with kind `protocol` for text that is not JSON. */
function parseJson(operation: string, text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new CoreError('protocol', `${operation}: the core returned text that is not JSON`, {
      cause: error,
    });
  }
}

/** Throws the `CoreError` of an error envelope (`{"error": {"kind", "message"}}`), if it is one. */
function throwIfEnvelope(operation: string, value: object): void {
  if (Array.isArray(value) || !Object.hasOwn(value, 'error')) {
    return;
  }
  const envelope = (value as { error: unknown }).error;
  const fields =
    typeof envelope === 'object' && envelope !== null
      ? (envelope as { kind?: unknown; message?: unknown })
      : {};
  const kind = KINDS_FROM_CORE.find((known) => known === fields.kind) ?? 'protocol';
  const message = typeof fields.message === 'string' ? fields.message : 'unknown error';
  throw new CoreError(kind, `${operation}: ${message}`);
}

/** A JSON object response, or the `CoreError` of an error envelope. */
function parseObject(operation: string, text: string): object {
  const value = parseJson(operation, text);
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new CoreError(
      'protocol',
      `${operation}: the core returned something other than an object`,
    );
  }
  throwIfEnvelope(operation, value);
  return value;
}

/** A JSON list response, or the `CoreError` of an error envelope. */
function parseList(operation: string, text: string): unknown[] {
  const value = parseJson(operation, text);
  if (typeof value === 'object' && value !== null) {
    throwIfEnvelope(operation, value);
  }
  if (!Array.isArray(value)) {
    throw new CoreError('protocol', `${operation}: the core returned something other than a list`);
  }
  return value;
}

/** A JSON list response or `null`, or the `CoreError` of an error envelope. */
function parseListOrNull(operation: string, text: string): unknown[] | null {
  const value = parseJson(operation, text);
  return value === null ? null : parseList(operation, text);
}

/**
 * Cuts text that is certainly over the size limit (its UTF-8 form is at least as long as its
 * UTF-16 length) to one code unit over it.
 */
export function boundText(text: string): string {
  return text.length > MAX_DOCUMENT_BYTES ? text.slice(0, MAX_DOCUMENT_BYTES + 1) : text;
}

/**
 * Parses `update()`'s text as `CoreWasm.update` does.
 *
 * @throws CoreError for an error envelope (`invalidOptions`, …) or text that is not an object.
 */
export function parseUpdate(text: string): UpdateResult {
  return parseObject('update', text) as UpdateResult;
}

/**
 * Parses `version()`'s text as `CoreWasm.version` does.
 *
 * @throws CoreError for an error envelope or text that is not an object.
 */
export function parseVersion(text: string): CoreVersion {
  return parseObject('version', text) as CoreVersion;
}

/** The preview options as the core takes them: only the known key, whatever else the object carries. */
export function previewOptionsJson(options: PreviewOptions): string {
  return JSON.stringify({ indentWidth: options.indentWidth });
}

/**
 * The JSON of what the editor already holds about a document (`clipboardMake`'s `reuse`,
 * `pastePrepare`'s `visible`), or `null` when it is longer than {@link MAX_DOCUMENT_BYTES}
 * characters: the core accepts at most three times that many bytes of UTF-8, which so many UTF-16
 * code units never exceed, and without it the core analyses the document itself.
 */
function knownJson(value: object): string | null {
  const text = JSON.stringify(value);
  return text.length > MAX_DOCUMENT_BYTES ? null : text;
}

/** Wraps one instance's glue functions; `memory` is its linear memory, when known. */
export function createCore(glue: GlueFunctions, memory: CoreMemory | null = null): CoreHandle {
  let trapped = false;

  function call(operation: string, run: () => string): string {
    if (trapped) {
      throw new CoreTrap(
        `${operation}: the compiler core stopped after an earlier internal error; start a new one with initCore()`,
      );
    }
    try {
      return run();
    } catch (error) {
      trapped = true;
      throw new CoreTrap(`${operation}: the compiler core stopped: ${describe(error)}`, {
        cause: error,
      });
    }
  }

  const object = (operation: string, run: () => string): object =>
    parseObject(operation, call(operation, run));
  const list = (operation: string, run: () => string): unknown[] =>
    parseList(operation, call(operation, run));

  const raw: RawCore = {
    version: () => call('version', () => glue.version()),
    update: (documentJson, optionsJson) => {
      const bounded = boundText(documentJson);
      const options = boundText(optionsJson);
      return call('update', () => glue.update(bounded, options));
    },
    scopeIndex: () => call('scopeIndex', () => glue.scope_index()),
  };

  const core: CoreWasm = {
    version: () => parseVersion(raw.version()),
    load: (bytes) => {
      const bounded =
        bytes.length > MAX_DOCUMENT_BYTES ? bytes.subarray(0, MAX_DOCUMENT_BYTES + 1) : bytes;
      return object('load', () => glue.load(bounded)) as LoadResult;
    },
    canonical: (documentJson) => {
      const bounded = boundText(documentJson);
      return object('canonical', () => glue.canonical(bounded)) as CanonicalResult;
    },
    update: (documentJson, options: PreviewOptions) =>
      parseUpdate(raw.update(documentJson, previewOptionsJson(options))),
    symbolsInScope: (blockId, input) => {
      const block = boundText(blockId);
      const name = input === null ? null : boundText(input);
      const text = call('symbolsInScope', () => glue.symbols_in_scope(block, name));
      return parseListOrNull('symbolsInScope', text) as SymbolInfo[] | null;
    },
    conversionTable: () =>
      list('conversionTable', () => glue.conversion_table()) as ConversionRow[],
    slotParse: (request) => {
      // Only the known keys cross, whatever else the object carries.
      const requestJson = boundText(
        JSON.stringify({
          tokens: request.tokens,
          names: request.names,
          draft: request.draft === true,
        }),
      );
      return object('slotParse', () => glue.slot_parse(requestJson)) as SlotParse;
    },
    quickLine: (request) => {
      // Only the known keys cross, whatever else the object carries.
      const requestJson = boundText(
        JSON.stringify({ tokens: request.tokens, names: request.names, std: request.std === true }),
      );
      return object('quickLine', () => glue.quick_line(requestJson)) as QuickLine;
    },
    clipboardMake: (documentJson, blockIds, options, reuse = null) => {
      const bounded = boundText(documentJson);
      const idsJson = boundText(JSON.stringify(blockIds));
      const optionsJson = previewOptionsJson(options);
      // Only the known keys cross, whatever else the objects carry.
      const reuseJson =
        reuse === null
          ? null
          : knownJson({
              contentHash: reuse.contentHash,
              indentWidth: reuse.indentWidth,
              // `module` is left out when it is undefined, as the core writes it.
              files: reuse.files.map((file) => ({
                path: file.path,
                kind: file.kind,
                module: file.module,
                contents: file.contents,
              })),
              sourceMap: reuse.sourceMap,
            });
      return object('clipboardMake', () =>
        glue.clipboard_make(bounded, idsJson, optionsJson, reuseJson),
      ) as ClipboardMakeResult;
    },
    pastePrepare: (clipboardText, documentJson, target, seedHex, visible = null) => {
      const payload = boundText(clipboardText);
      const bounded = boundText(documentJson);
      // Only the known keys cross, whatever else the object carries.
      const targetJson = boundText(
        JSON.stringify({ module: target.module, block: target.block, input: target.input }),
      );
      const seed = boundText(seedHex);
      const visibleJson =
        visible === null
          ? null
          : knownJson({ contentHash: visible.contentHash, symbols: visible.symbols });
      return object('pastePrepare', () =>
        glue.paste_prepare(payload, bounded, targetJson, seed, visibleJson),
      ) as PastePrepareResult;
    },
  };

  if (memory !== null) {
    memories.set(core, memory);
  }

  return {
    core,
    raw,
    get trapped() {
      return trapped;
    },
    memoryBytes: () => memory?.buffer.byteLength ?? null,
  };
}
