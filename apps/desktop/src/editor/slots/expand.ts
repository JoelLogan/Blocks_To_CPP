/**
 * *Expand into blocks* (docs/plans/m3-contracts/expr-slots.md §2.3): a slot's parsed expression
 * becomes nested blocks (./mapping.ts says which), built through the catalog with new IDs, as one
 * undo step. The slot's input then shows its catalog default under the new block, as for a block
 * dropped there; the keyboard cursor goes to the new block and the screen reader hears
 * *Expanded into 2 blocks*.
 *
 * It is offered on an expression shadow in an input of a block of the canvas that can be edited,
 * when the slot is not a draft, parses, and its root has a block.
 *
 * The shared parts of *Expand* and *Collapse* live here too: where a slot is, what the mapping
 * reads there, and {@link SlotShadowEvent}, which puts an input's shadow back on undo.
 */
import type { BdmBlock, TokenJson } from '@blocks2cpp/b2c-core-wasm';
import {
  EXPR_SHADOW_TYPE,
  EXPR_TEXT_FIELD,
  EXPR_VALUE_FIELD,
  SlotValueEvent,
  catalogBlock,
  exprShadowState,
  getEditorServices,
  isExprShadowType,
  newId,
  readExprShadow,
  tokensEqual,
  type SymbolInfo,
  type TypeClass,
} from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import { announceOn } from '../keyboard/plugin';
import { buildBlockTree, withoutEvents } from '../sync/bdmToWorkspace';
import { valueInputDef } from '../sync/catalog';
import { countBlocks, expandTokens, type MappingContext } from './mapping';

/** The event type of {@link SlotShadowEvent}. */
export const SLOT_SHADOW_EVENT = 'b2c_slot_shadow';

/** Where a slot is: the block and input its shadow fills. */
export interface SlotPlace {
  readonly parent: Blockly.Block;
  readonly input: string;
}

/** The block and input of an expression shadow on a canvas, or null for any other block. */
export function slotPlace(shadow: Blockly.Block): SlotPlace | null {
  if (!shadow.isShadow() || !isExprShadowType(shadow.type)) {
    return null;
  }
  const parent = shadow.getParent();
  const input = parent?.getInputWithBlock(shadow)?.name;
  return parent === null || input === undefined ? null : { parent, input };
}

/** Whether blocks at `block` may be changed: on a canvas (not a flyout) that can be edited. */
export function editableHere(block: Blockly.Block): boolean {
  return (
    !block.isDeadOrDying() &&
    !block.isInFlyout &&
    !block.workspace.isReadOnly() &&
    !block.workspace.isFlyout &&
    block.isEditable()
  );
}

/**
 * What the mapping reads at input `input` of `parent`: the core's `slot_parse`, and the symbols the
 * scope query sees there (or the analysis's symbol of that ID, for one it does not list).
 */
export function mappingContextAt(parent: Blockly.Block, input: string): MappingContext {
  let byId: Map<string, SymbolInfo> | null = null;
  const guarded = <T>(what: string, ask: () => T, fallback: T): T => {
    try {
      return ask();
    } catch (error: unknown) {
      console.warn(`The editor services could not answer: ${what}`, error);
      return fallback;
    }
  };
  return {
    parse: (tokens) =>
      guarded(
        'slot_parse',
        () =>
          getEditorServices().slots?.parse?.({
            tokens,
            names: tokens.filter((token) => 'ref' in token).map(() => null),
          }) ?? null,
        null,
      ),
    symbol: (id) => {
      byId ??= new Map(
        guarded('symbols', () => getEditorServices().symbols.symbolsAt(parent.id, input), []).map(
          (symbol) => [symbol.id, symbol],
        ),
      );
      return (
        byId.get(id) ??
        guarded('symbol', () => getEditorServices().types.symbol?.(id) ?? null, null)
      );
    },
  };
}

/** Runs `change` without recording its Blockly events for undo (they are still fired). */
export function unrecorded<T>(change: () => T): T {
  const record = Blockly.Events.getRecordUndo();
  Blockly.Events.setRecordUndo(false);
  try {
    return change();
  } finally {
    Blockly.Events.setRecordUndo(record);
  }
}

/** Runs `change` as one undo step: in the event group open now, or in a new one. */
export function asOneStep<T>(change: () => T): T {
  const outer = Blockly.Events.getGroup();
  if (outer === '') {
    Blockly.Events.setGroup(true);
  }
  try {
    return change();
  } finally {
    if (outer === '') {
      Blockly.Events.setGroup(false);
    }
  }
}

/** The type class of input `input` of `parent`: the catalog's, or the shadow state's. */
export function inputCheck(
  parent: Blockly.Block,
  input: string,
  state: Blockly.serialization.blocks.State | null,
): TypeClass {
  const def = catalogBlock(parent.type);
  const inputDef = def === undefined ? null : valueInputDef(def, input);
  if (inputDef !== null) {
    return inputDef.check;
  }
  const extra = state?.extraState as { check?: TypeClass } | undefined;
  return extra?.check ?? 'any';
}

/**
 * The shadow input `input` of `parent` shows when it holds nothing: its catalog default (absent from
 * the file), or none for an input without one. Null too for a block outside the catalog.
 */
export function defaultShadowState(
  parent: Blockly.Block,
  input: string,
): Blockly.serialization.blocks.State | null {
  const def = catalogBlock(parent.type);
  const inputDef = def === undefined ? null : valueInputDef(def, input);
  if (inputDef === null || inputDef.default.length === 0) {
    return null;
  }
  return exprShadowState(inputDef.default, false, inputDef.check, true);
}

/**
 * An input's shadow changed with *Expand* or *Collapse*: the shadow under the new block, or the
 * slot that replaced the blocks. Undo puts the shadow it had back, redo the new one, whether a
 * block covers the input or not; Blockly's own events of the change are not recorded.
 */
export class SlotShadowEvent extends Blockly.Events.BlockBase {
  override type = SLOT_SHADOW_EVENT;
  /** The input whose shadow changed. */
  input: string;
  /** The shadow before (Blockly's state, or null for none). */
  oldState: Blockly.serialization.blocks.State | null;
  /** The shadow after. */
  newState: Blockly.serialization.blocks.State | null;

  constructor(
    block?: Blockly.Block,
    input = '',
    oldState: Blockly.serialization.blocks.State | null = null,
    newState: Blockly.serialization.blocks.State | null = null,
  ) {
    super(block);
    this.input = input;
    this.oldState = oldState;
    this.newState = newState;
  }

  override isNull(): boolean {
    return JSON.stringify(this.oldState) === JSON.stringify(this.newState);
  }

  override run(forward: boolean): void {
    const id = this.blockId;
    const block = id === undefined ? null : this.getEventWorkspace_().getBlockById(id);
    const connection = block?.getInput(this.input)?.connection ?? null;
    if (block === null || connection === null) {
      console.warn('The slot whose shadow changed is gone');
      return;
    }
    unrecorded(() => {
      connection.setShadowState(forward ? this.newState : this.oldState);
    });
    if (Blockly.Events.isEnabled()) {
      Blockly.Events.fire(new SlotValueEvent(block));
    }
  }
}

/** Gives input `input` of `parent` the shadow `state` as one recorded {@link SlotShadowEvent}. */
export function changeShadow(
  parent: Blockly.Block,
  input: string,
  state: Blockly.serialization.blocks.State | null,
  before: Blockly.serialization.blocks.State | null,
): void {
  const connection = parent.getInput(input)?.connection ?? null;
  if (connection === null) {
    return;
  }
  unrecorded(() => {
    connection.setShadowState(state);
  });
  if (Blockly.Events.isEnabled()) {
    Blockly.Events.fire(new SlotShadowEvent(parent, input, before, state));
  }
}

/** Says `text` in the editor's live region of `workspace`. */
export function announce(workspace: Blockly.Workspace, text: string): void {
  announceOn(workspace, text);
}

/** What *Expand* would build for `shadow`, with IDs from `makeId`, or null when it is not offered. */
export function expandPlan(
  shadow: Blockly.Block,
  makeId: () => string = () => newId('blk'),
): BdmBlock | null {
  const place = slotPlace(shadow);
  if (place === null || shadow.isInFlyout || !editableHere(place.parent)) {
    return null;
  }
  const value = readExprShadow(shadow);
  if (value === null || value.draft || value.tokens.length === 0) {
    return null;
  }
  return expandTokens(value.tokens, mappingContextAt(place.parent, place.input), makeId);
}

/** Whether *Expand into blocks* is offered on `shadow`. */
export function canExpand(shadow: Blockly.Block): boolean {
  return expandPlan(shadow, () => '') !== null;
}

/** The text announced after *Expand*. */
export function expandedText(count: number): string {
  return count === 1 ? 'Expanded into 1 block' : `Expanded into ${String(count)} blocks`;
}

/**
 * *Expand into blocks* on `shadow`, as one undo step; returns the new block, or null when it is not
 * offered there (or the connection checker refuses the new block, which then is not kept).
 */
export function expandSlot(shadow: Blockly.Block): Blockly.Block | null {
  const plan = expandPlan(shadow);
  const place = slotPlace(shadow);
  const connection = place?.parent.getInput(place.input)?.connection ?? null;
  if (plan === null || place === null || connection === null) {
    return null;
  }
  const { parent, input } = place;
  const workspace = parent.workspace;
  const before = connection.getShadowState(true);
  const at = parent.getRelativeToSurfaceXY();
  const root = asOneStep(() => {
    const built = buildBlockTree(workspace, plan, { kind: 'top', x: at.x, y: at.y });
    const output = built.outputConnection;
    if (
      output === null ||
      !connection.getConnectionChecker().canConnect(connection, output, false)
    ) {
      withoutEvents(() => {
        built.dispose(false);
      });
      return null;
    }
    if (Blockly.Events.isEnabled()) {
      Blockly.Events.fire(new Blockly.Events.BlockCreate(built));
    }
    connection.connect(output);
    changeShadow(parent, input, defaultShadowState(parent, input), before);
    return built;
  });
  if (root === null) {
    console.warn('The connection checker refused the expanded blocks');
    return null;
  }
  if (root instanceof Blockly.BlockSvg) {
    Blockly.getFocusManager().focusNode(root);
  }
  announce(workspace, expandedText(countBlocks(plan)));
  return root;
}

/** Whether a shadow reads back exactly `tokens` (not a draft). */
export function readsBack(shadow: Blockly.Block | null, tokens: readonly TokenJson[]): boolean {
  const read = shadow === null ? null : readExprShadow(shadow);
  return read !== null && !read.draft && tokensEqual(read.tokens, tokens);
}

/** The several-token shadow's state for `tokens`, whatever they are. */
export function tokensShadowState(
  tokens: readonly TokenJson[],
  check: TypeClass,
): Blockly.serialization.blocks.State {
  return {
    type: EXPR_SHADOW_TYPE.tokens,
    extraState: { check, absent: false, draft: false, tokens: [...tokens] },
  };
}

/**
 * Gives a slot's shadow the keyboard focus: the shadow itself when it is one field (a number), else
 * the field that opens its editor.
 */
export function focusSlot(shadow: Blockly.Block | null): void {
  if (!(shadow instanceof Blockly.BlockSvg) || shadow.isDeadOrDying()) {
    return;
  }
  const field = shadow.isSimpleReporter()
    ? null
    : (shadow.getField(EXPR_TEXT_FIELD) ?? shadow.getField(EXPR_VALUE_FIELD));
  Blockly.getFocusManager().focusNode(field ?? shadow);
}
