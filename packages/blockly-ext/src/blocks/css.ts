/**
 * The few CSS rules the Blocks2Cpp blocks add to Blockly's (fixed text, no user content). The CSP
 * allows inline styles (`style-src 'unsafe-inline'`, docs/spec/08-security.md §8.8) because Blockly
 * injects its own the same way.
 */
import * as Blockly from 'blockly/core';

import { SLOT_PALETTE, SLOT_TOKEN_KINDS, type ThemeMode } from '../theme/themes';

/** CSS classes used by the blocks. */
export const B2C_CSS_CLASS = Object.freeze({
  /** The part of an expression a diagnostic points at. */
  tokenHighlight: 'b2cTokenHighlight',
  /** An expression kept as an unfinished draft. */
  draft: 'b2cExprDraft',
  /** The "Missing pack" badge of a placeholder block. */
  missingPack: 'b2cMissingPackBadge',
});

/**
 * The expression slots' token colours and underlines (docs/plans/m3-contracts/expr-slots.md §2.2):
 * `fill` for the block's SVG text and `color` for the editor's mirror, per theme (Blockly puts the
 * theme's class on the injection `div` and on the widget `div` of an open editor).
 */
function slotCss(): string {
  const rules: string[] = [];
  for (const mode of ['light', 'dark'] as const satisfies readonly ThemeMode[]) {
    const palette = SLOT_PALETTE[mode];
    const theme = `.b2c-${mode}-theme`;
    for (const kind of SLOT_TOKEN_KINDS) {
      const colour = palette.tokens[kind];
      rules.push(`${theme} .b2c-tok-${kind} { fill: ${colour}; color: ${colour}; }`);
    }
    rules.push(
      `${theme} .b2c-tok-error { text-decoration: underline wavy ${palette.error}; ` +
        `text-decoration-skip-ink: none; }`,
      `${theme}.b2c-expr-editor .b2c-expr-mirror { background: ${palette.background}; }`,
      `${theme}.b2c-expr-editor .b2c-expr-input { caret-color: ${palette.tokens.op}; }`,
    );
  }
  return rules.join('\n');
}

const CSS = `
.b2c-tok-text {
  text-decoration: underline dotted;
}
.b2c-tok-mark {
  text-decoration: underline;
}
.b2c-expr-editor .b2c-expr-mirror {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  box-sizing: border-box;
  padding: 0 4px;
  overflow: hidden;
  white-space: pre;
  border-radius: inherit;
  pointer-events: none;
  font: inherit;
}
.b2c-expr-editor input.b2c-expr-input {
  position: relative;
  padding: 0 4px;
  text-align: left;
  color: transparent;
  background: transparent;
  font: inherit;
}
.b2c-expr-editor input.b2c-expr-input::selection {
  color: transparent;
  background: rgba(29, 79, 184, 0.3);
}
.b2c-expr-editor .b2c-expr-message {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
${slotCss()}
.blocklyText.${B2C_CSS_CLASS.tokenHighlight} {
  text-decoration: underline;
  font-weight: bold;
}
.blocklyText.${B2C_CSS_CLASS.draft} {
  font-style: italic;
}
.blocklyText.${B2C_CSS_CLASS.missingPack} {
  font-weight: bold;
}
.blocklyText.b2c-mark {
  font-style: italic;
}
.b2c-gear-popover {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-width: calc(100vw - 32px);
  padding: 6px 8px;
  font-family: var(--b2c-font, sans-serif);
  font-size: 0.875rem;
  color: var(--b2c-text, #1a1a1a);
}
.b2c-gear-popover label {
  display: flex;
  gap: 6px;
  align-items: center;
}
.b2c-type-picker {
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 18rem;
  max-width: calc(100vw - 32px);
  padding: 4px;
  font-family: var(--b2c-font, sans-serif);
  font-size: 0.875rem;
  color: var(--b2c-text, #1a1a1a);
}
.b2c-type-picker-path {
  color: var(--b2c-text-muted, #555);
  overflow-wrap: anywhere;
}
.b2c-type-picker-search {
  font: inherit;
  color: inherit;
  background: var(--b2c-surface, #fff);
  border: 1px solid var(--b2c-control-border, #767676);
  border-radius: 4px;
  padding: 4px 6px;
}
.b2c-type-picker-search:focus {
  outline: 2px solid var(--b2c-focus, #1a56db);
  outline-offset: 1px;
}
.b2c-type-picker-list {
  max-height: 16rem;
  overflow-y: auto;
}
.b2c-type-picker-heading {
  padding: 4px 6px 2px;
  font-size: 0.75rem;
  font-weight: bold;
  color: var(--b2c-text-muted, #555);
}
.b2c-type-picker-option {
  padding: 3px 6px;
  border-radius: 4px;
  cursor: default;
  overflow-wrap: anywhere;
}
.b2c-type-picker-option[aria-selected='true'] {
  background: var(--b2c-selected, #dbe7ff);
  outline: 1px solid var(--b2c-focus, #1a56db);
}
.b2c-type-picker-option[aria-current='true'] {
  font-weight: bold;
}
.b2c-type-picker-empty,
.b2c-type-picker-status {
  padding: 2px 6px;
  color: var(--b2c-text-muted, #555);
}
`;

let registered = false;

/**
 * Adds the rules once. Before the first workspace is injected they join Blockly's stylesheet;
 * afterwards (Blockly accepts no more) they go into a `<style>` element of their own.
 */
export function registerB2cCss(): void {
  if (registered) {
    return;
  }
  registered = true;
  try {
    Blockly.Css.register(CSS);
  } catch {
    if (typeof document !== 'undefined') {
      const style = document.createElement('style');
      style.dataset['b2c'] = 'blocks';
      style.textContent = CSS;
      document.head.append(style);
    }
  }
}
