/**
 * What an expression slot holds while its editor is open (docs/plans/m3-contracts/expr-slots.md
 * §2.2): the tokens typed so far, so that the document read from the canvas, and with it the
 * preview and the analysis, follow the typing before the edit is committed as one undo step; and
 * the drawing that waits meanwhile (R13p, below).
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

/**
 * Drawing held while the expression editor of a slot is open (R13p): the slot's shadow and the
 * block it is the slot of are not drawn again per keystroke, because Blockly 12 draws a block
 * again with every block above it in its stack, which at the end of a long `main` takes most of a
 * second. The editor's input and mirror show the text, its colours and its problem meanwhile;
 * what would have been drawn is kept, by what it is, and drawn when typing pauses or the editor
 * closes ({@link drawHeld}).
 */
interface Hold {
  /** What waits to be drawn, by what it is: a later one of the same kind replaces it. */
  readonly pending: Map<string, () => void>;
  /** Tells the editor that something waits. */
  readonly wake: () => void;
}

const holds = new WeakMap<Blockly.Block, Hold>();

/** Holds the drawing of `block` until {@link drawHeld} (`wake` is told when something waits). */
export function holdDrawing(block: Blockly.Block, wake: () => void): void {
  if (!holds.has(block)) {
    holds.set(block, { pending: new Map(), wake });
  }
}

/**
 * Whether the drawing of `block` is held; when it is, `draw` is kept under `key` (in place of an
 * earlier one) until {@link drawHeld}, and the caller draws nothing now.
 */
export function deferDrawing(block: Blockly.Block, key: string, draw: () => void): boolean {
  const hold = holds.get(block);
  if (hold === undefined) {
    return false;
  }
  hold.pending.set(key, draw);
  hold.wake();
  return true;
}

/**
 * Draws what waits on `block`, in the order it was first kept; with `release`, its drawing is no
 * longer held after that.
 */
export function drawHeld(block: Blockly.Block, release: boolean): void {
  const hold = holds.get(block);
  if (hold === undefined) {
    return;
  }
  // Not held while it draws, so what it draws is drawn and not kept again.
  holds.delete(block);
  try {
    for (const draw of hold.pending.values()) {
      draw();
    }
  } finally {
    if (!release) {
      holds.set(block, { pending: new Map(), wake: hold.wake });
    }
  }
}
