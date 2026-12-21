/**
 * What an expression slot holds while its editor is open (docs/plans/m3-contracts/expr-slots.md
 * §2.2): the tokens typed so far, so that the document read from the canvas, and with it the
 * preview and the analysis, follow the typing before the edit is committed as one undo step.
 */
import type * as Blockly from 'blockly/core';

import type { TokenJson } from '../generated/catalog';

/** The tokens of a slot being edited, and whether they are a draft. */
export interface LiveSlotValue {
  readonly tokens: readonly TokenJson[];
  readonly draft: boolean;
}

const live = new WeakMap<Blockly.Block, LiveSlotValue>();

/** What the editor open on `shadow` holds now, or undefined when none is open. */
export function liveSlotValue(shadow: Blockly.Block): LiveSlotValue | undefined {
  return live.get(shadow);
}

/** Records what the editor open on `shadow` holds, or with `null` that it closed. */
export function setLiveSlotValue(shadow: Blockly.Block, value: LiveSlotValue | null): void {
  if (value === null) {
    live.delete(shadow);
  } else {
    live.set(shadow, value);
  }
}
