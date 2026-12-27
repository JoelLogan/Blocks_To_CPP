/**
 * What the expression-slot editor of blockly-ext asks of the app (docs/plans/m3-contracts/
 * expr-slots.md §2.2): the core's `slot_parse` (on the main instance, synchronously, like
 * `canonical`), whether standard names are visible at a slot, which namespace a definition is in
 * (so `geo::area` resolves), which namespace a slot is in and which user namespaces are nominated
 * there (for C++'s lookup of a typed name, `B2C-E0216`), the editor's accessible name, and its
 * announcements.
 *
 * The namespace of a definition comes from the workspace (decided for R13b): the namespace block
 * around the symbol's declaring block, or, for a block of another module, around it in the open
 * document. `SymbolInfo` and the scope query are unchanged.
 */
import type { BdmDocument, CoreWasm, PreviewResult, SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import {
  B2cSymbolDeclField,
  STD_NAMESPACE_VALUE,
  type SlotServices,
} from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import { type DocumentIndex, indexDocument } from '../diagnostics/blockPath';
import { describeBlock } from '../keyboard/labels';
import { announceOn } from '../keyboard/plugin';

/** The namespace block (program.namespace) and its name field. */
const NAMESPACE_BLOCK = 'program.namespace';
const NAMESPACE_NAME = 'NAME';
/** *use namespace … in this file* and *use namespace … here*, with their namespace field. */
const USE_IN_FILE = 'program.use_namespace';
const USE_HERE = 'program.use_namespace_here';
const USE_FIELD = 'NS';

/** What the slot services read. */
export interface SlotServiceDeps {
  /** The running compiler core, or `null`. */
  readonly core: () => CoreWasm | null;
  /** The latest preview (its symbols say where each one is declared), or `null`. */
  readonly preview: () => PreviewResult | null;
  /** The open document, or `null`. */
  readonly document: () => BdmDocument | null;
  /** The canvas. */
  readonly workspace: Blockly.Workspace;
}

/** The symbol a declaration field holds, or null. */
function declaredSym(value: unknown): string | null {
  return typeof value === 'object' &&
    value !== null &&
    typeof (value as { sym?: unknown }).sym === 'string'
    ? (value as { sym: string }).sym
    : null;
}

/** The namespace a block of the canvas is in: the symbol of the nearest namespace block around it. */
function namespaceOnCanvas(block: Blockly.Block): string | null {
  for (let at = block.getSurroundParent(); at !== null; at = at.getSurroundParent()) {
    if (at.type === NAMESPACE_BLOCK) {
      const field = at.getField(NAMESPACE_NAME);
      return field instanceof B2cSymbolDeclField ? (field.getDecl()?.sym ?? null) : null;
    }
  }
  return null;
}

/** The namespace a block of the document is in, from its index, or null. */
function namespaceInDocument(index: DocumentIndex, blockId: string): string | null {
  const seen = new Set<string>();
  let parent = index.blocks.get(blockId)?.parent ?? null;
  while (parent !== null && !seen.has(parent)) {
    seen.add(parent);
    const place = index.blocks.get(parent);
    if (place === undefined) {
      return null;
    }
    if (place.block.type === NAMESPACE_BLOCK) {
      return declaredSym(place.block.fields?.[NAMESPACE_NAME]);
    }
    parent = place.parent;
  }
  return null;
}

/** The name a namespace block's declaration field holds, or null. */
function declaredName(value: unknown): string | null {
  return typeof value === 'object' &&
    value !== null &&
    typeof (value as { name?: unknown }).name === 'string'
    ? (value as { name: string }).name
    : null;
}

/** The names of the namespace blocks around `block` and of `block` itself, outermost first. */
function namesOnCanvas(block: Blockly.Block): string[] {
  const names: string[] = [];
  for (let at: Blockly.Block | null = block; at !== null; at = at.getSurroundParent()) {
    if (at.type === NAMESPACE_BLOCK) {
      const field = at.getField(NAMESPACE_NAME);
      names.unshift(field instanceof B2cSymbolDeclField ? (field.getDecl()?.name ?? '') : '');
    }
  }
  return names;
}

/** The names of the namespace blocks around block `blockId` of the document and its own. */
function namesInDocument(index: DocumentIndex, blockId: string): string[] {
  const names: string[] = [];
  const seen = new Set<string>();
  for (let at: string | null = blockId; at !== null && !seen.has(at);) {
    seen.add(at);
    const place = index.blocks.get(at);
    if (place === undefined) {
      break;
    }
    if (place.block.type === NAMESPACE_BLOCK) {
      names.unshift(declaredName(place.block.fields?.[NAMESPACE_NAME]) ?? '');
    }
    at = place.parent;
  }
  return names;
}

/** Whether a *use namespace* block names `std` and takes part in the program. */
function usesStd(block: Blockly.Block): boolean {
  return block.getFieldValue(USE_FIELD) === STD_NAMESPACE_VALUE && block.isEnabled();
}

/** The user namespace a *use namespace* block nominates (its symbol ID), if it takes part. */
function usedUserNamespace(block: Blockly.Block): string | null {
  const value: unknown = block.getFieldValue(USE_FIELD);
  // Standard namespaces are written `::std`, `::std::chrono`; a user namespace by its symbol.
  return block.isEnabled() && typeof value === 'string' && value !== '' && !value.startsWith('::')
    ? value
    : null;
}

/** The statement a value block is part of: itself, or the block its value goes into. */
function statementOf(block: Blockly.Block): Blockly.Block {
  let at = block;
  while (at.outputConnection !== null) {
    const parent = at.getParent();
    if (parent === null) {
      break;
    }
    at = parent;
  }
  return at;
}

/** Creates the slot services of the editor of `deps.workspace`. */
export function createSlotServices(deps: SlotServiceDeps): SlotServices {
  let indexed: BdmDocument | null = null;
  let index: DocumentIndex | null = null;
  const documentIndex = (): DocumentIndex | null => {
    const document = deps.document();
    if (document !== indexed) {
      indexed = document;
      index = document === null ? null : indexDocument(document);
    }
    return index;
  };
  let symbolsOf: PreviewResult | null = null;
  let byId = new Map<string, SymbolInfo>();
  const symbol = (id: string): SymbolInfo | undefined => {
    const preview = deps.preview();
    if (preview !== symbolsOf) {
      symbolsOf = preview;
      byId = new Map((preview?.symbols ?? []).map((info) => [info.id, info]));
    }
    return byId.get(id);
  };
  return {
    parse: (request) => {
      const core = deps.core();
      if (core === null) {
        return null;
      }
      try {
        return core.slotParse(request);
      } catch (error: unknown) {
        console.warn('The core could not parse the expression slot', error);
        return null;
      }
    },
    stdVisible: (blockId) => {
      if (deps.document()?.project.options.usingNamespaceStd === true) {
        return true;
      }
      const workspace = deps.workspace;
      if (workspace.getBlocksByType(USE_IN_FILE, false).some(usesStd)) {
        return true;
      }
      const block = workspace.getBlockById(blockId);
      // Every block before the slot's statement, in its list and in the lists around it.
      for (
        let at = block === null ? null : statementOf(block).getPreviousBlock();
        at !== null;
        at = at.getPreviousBlock()
      ) {
        if (at.type === USE_HERE && usesStd(at)) {
          return true;
        }
      }
      return false;
    },
    namespaceAt: (blockId) => {
      const block = deps.workspace.getBlockById(blockId);
      return block === null ? null : namespaceOnCanvas(block);
    },
    nominatedAt: (blockId) => {
      const workspace = deps.workspace;
      const found = new Set<string>();
      for (const use of workspace.getBlocksByType(USE_IN_FILE, false)) {
        const id = usedUserNamespace(use);
        if (id !== null) {
          found.add(id);
        }
      }
      const block = workspace.getBlockById(blockId);
      // Every block before the slot's statement, in its list and in the lists around it.
      for (
        let at = block === null ? null : statementOf(block).getPreviousBlock();
        at !== null;
        at = at.getPreviousBlock()
      ) {
        const id = at.type === USE_HERE ? usedUserNamespace(at) : null;
        if (id !== null) {
          found.add(id);
        }
      }
      return [...found];
    },
    namespaceNames: (nsId) => {
      const workspace = deps.workspace;
      for (const block of workspace.getBlocksByType(NAMESPACE_BLOCK, false)) {
        const field = block.getField(NAMESPACE_NAME);
        if (field instanceof B2cSymbolDeclField && field.getDecl()?.sym === nsId) {
          return namesOnCanvas(block);
        }
      }
      const known = documentIndex();
      if (known === null) {
        return null;
      }
      for (const [id, place] of known.blocks) {
        if (
          place.block.type === NAMESPACE_BLOCK &&
          declaredSym(place.block.fields?.[NAMESPACE_NAME]) === nsId
        ) {
          return namesInDocument(known, id);
        }
      }
      return null;
    },
    namespaceOf: (symId) => {
      const declBlock = symbol(symId)?.declBlock;
      if (declBlock === undefined) {
        return null;
      }
      const block = deps.workspace.getBlockById(declBlock);
      if (block !== null) {
        return namespaceOnCanvas(block);
      }
      const known = documentIndex();
      return known === null ? null : namespaceInDocument(known, declBlock);
    },
    label: (parent, input) => {
      const names = documentIndex()?.names ?? new Map<string, string>();
      return `Expression for ${input} in “${describeBlock(parent, names)}”`;
    },
    announce: (workspace, text) => announceOn(workspace, text),
  };
}
