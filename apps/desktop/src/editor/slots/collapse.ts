/**
 * *Collapse to text* (docs/plans/m3-contracts/expr-slots.md §2.3, decision EXP-11): a value block
 * whose whole subtree slot syntax can say becomes a slot in its parent's input, as one undo step:
 * the subtree's tokens (./mapping.ts writes them) go into the input and its blocks are deleted.
 * The keyboard cursor goes to the new slot and the screen reader hears *Collapsed to text*.
 *
 * It is offered on a value block in an input of a block of the canvas that can be edited, when
 * every block of its subtree can be deleted and ./mapping.ts's `collapseTokens` writes it.
 */
import type { TokenJson } from '@blocks2cpp/b2c-core-wasm';
import { exprShadowState, isExprShadowType } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import { descendantsOf } from '../sync/traverse';
import { readBlockTrees } from '../sync/workspaceToBdm';
import {
  announce,
  asOneStep,
  changeShadow,
  editableHere,
  focusSlot,
  inputCheck,
  mappingContextAt,
  readsBack,
  tokensShadowState,
  unrecorded,
} from './expand';
import { collapseTokens } from './mapping';

/** What is announced after *Collapse*. */
export const COLLAPSED_TEXT = 'Collapsed to text';

/** The block and input a value block is plugged into, or null. */
function placeOf(block: Blockly.Block): { parent: Blockly.Block; input: string } | null {
  if (block.isShadow() || block.outputConnection === null) {
    return null;
  }
  const parent = block.getParent();
  const input = parent?.getInputWithBlock(block)?.name;
  if (
    parent === null ||
    input === undefined ||
    parent.getInput(input)?.type !== Blockly.inputs.inputTypes.VALUE
  ) {
    return null;
  }
  return { parent, input };
}

/** The tokens *Collapse* would write for `block`, or null when it is not offered. */
export function collapsePlan(block: Blockly.Block): TokenJson[] | null {
  const place = placeOf(block);
  if (place === null || !editableHere(block) || !editableHere(place.parent)) {
    return null;
  }
  for (const part of descendantsOf(block)) {
    if (part.isShadow() ? !isExprShadowType(part.type) : !part.isDeletable()) {
      return null;
    }
  }
  const [node] = readBlockTrees([block], false);
  return node === undefined
    ? null
    : collapseTokens(node, mappingContextAt(place.parent, place.input));
}

/** Whether *Collapse to text* is offered on `block`. */
export function canCollapse(block: Blockly.Block): boolean {
  return collapsePlan(block) !== null;
}

/**
 * *Collapse to text* on `block`, as one undo step; returns the slot's new shadow, or null when it
 * is not offered there.
 */
export function collapseBlock(block: Blockly.Block): Blockly.Block | null {
  const tokens = collapsePlan(block);
  const place = placeOf(block);
  const connection = place?.parent.getInput(place.input)?.connection ?? null;
  if (tokens === null || place === null || connection === null) {
    return null;
  }
  const { parent, input } = place;
  const workspace = parent.workspace;
  const shadow = asOneStep(() => {
    const before = connection.getShadowState(true);
    block.dispose(false);
    const check = inputCheck(parent, input, before);
    let state = exprShadowState(tokens, false, check, false);
    unrecorded(() => {
      connection.setShadowState(state);
    });
    if (!readsBack(connection.targetBlock(), tokens)) {
      // An editable one-token shadow would change the value: the several-token one keeps it.
      state = tokensShadowState(tokens, check);
    }
    changeShadow(parent, input, state, before);
    return connection.targetBlock();
  });
  focusSlot(shadow);
  announce(workspace, COLLAPSED_TEXT);
  return shadow;
}
