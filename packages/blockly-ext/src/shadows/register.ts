/**
 * The Blockly definitions of the expression shadow types (see ./types.ts). Every one is an
 * editable slot (docs/plans/m3-contracts/expr-slots.md §2.2, decision EXP-2): the one-token shadows
 * keep their look and their quick editors, and open the expression editor (./edit.ts) for anything
 * else; the several-token shadow shows its tokens coloured, in an expression field.
 */
import * as Blockly from 'blockly/core';

import { B2C_CSS_CLASS } from '../blocks/css';
import { ZELOS_OUTPUT_SHAPE } from '../blocks/shape';
import { B2cDropdownField } from '../fields/dropdown';
import { B2cExprField, EXPR_TEXT_FIELD } from '../fields/expr';
import { B2cNumberField } from '../fields/number';
import { B2cSymbolRefField } from '../fields/symbol-ref';
import { B2cTextField } from '../fields/text';
import { EXPRESSION_BLOCK_STYLE } from '../theme/themes';
import { bindSlotKeys, slotInlineEditor, typeExpressionFrom } from './edit';
import { DRAFT_FIELD, renderTokens, shownProblems, type ExprShadowBlock } from './render';
import { isExprShadowExtra } from './state';
import { copyTokens } from './tokens';
import { EXPR_SHADOW_TYPE, EXPR_VALUE_FIELD, type ExprShadowExtra } from './types';

export type { ExprShadowBlock } from './render';

const EMPTY_EXTRA: ExprShadowExtra = Object.freeze({
  check: 'any',
  absent: false,
  draft: false,
  tokens: Object.freeze([]),
});

/** The parts every expression shadow shares: style, output and its expression state. */
const SHADOW_MIXIN = {
  saveExtraState(this: ExprShadowBlock): ExprShadowExtra {
    const { check, absent, draft, tokens } = this.b2cExpr;
    return { check, absent, draft, tokens: copyTokens(tokens) };
  },

  loadExtraState(this: ExprShadowBlock, state: unknown): void {
    if (!isExprShadowExtra(state)) {
      return;
    }
    this.b2cExpr = Object.freeze({
      check: state.check,
      absent: state.absent,
      draft: state.draft,
      tokens: Object.freeze(copyTokens(state.tokens)),
    });
    this.setOutputShape(
      state.check === 'bool' ? ZELOS_OUTPUT_SHAPE.hexagonal : ZELOS_OUTPUT_SHAPE.round,
    );
    renderTokens(this);
  },
};

/** A Blocks2Cpp field as Blockly's general field type (`Input.appendField` cannot infer it). */
function asField(field: Blockly.Field): Blockly.Field {
  return field;
}

function initShadow(block: ExprShadowBlock): Blockly.Input {
  block.b2cExpr = EMPTY_EXTRA;
  block.b2cHighlight = null;
  block.b2cProblems = [];
  block.b2cParseProblem = null;
  block.setStyle(EXPRESSION_BLOCK_STYLE);
  block.setOutput(true, null);
  block.setOutputShape(ZELOS_OUTPUT_SHAPE.round);
  if (block instanceof Blockly.BlockSvg) {
    bindSlotKeys(block);
  }
  return block.appendDummyInput('b2c_row0');
}

const DEFINITIONS: Readonly<Record<string, object>> = {
  [EXPR_SHADOW_TYPE.num]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      initShadow(this).appendField(
        asField(new B2cNumberField('0', { inlineEditor: slotInlineEditor })),
        EXPR_VALUE_FIELD,
      );
    },
  },
  [EXPR_SHADOW_TYPE.str]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      initShadow(this)
        .appendField(new Blockly.FieldLabel('"'))
        .appendField(
          asField(new B2cTextField('', { inlineEditor: slotInlineEditor })),
          EXPR_VALUE_FIELD,
        )
        .appendField(new Blockly.FieldLabel('"'));
    },
  },
  [EXPR_SHADOW_TYPE.chr]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      initShadow(this)
        .appendField(new Blockly.FieldLabel("'"))
        .appendField(
          asField(new B2cTextField('a', { singleChar: true, inlineEditor: slotInlineEditor })),
          EXPR_VALUE_FIELD,
        )
        .appendField(new Blockly.FieldLabel("'"));
    },
  },
  [EXPR_SHADOW_TYPE.kw]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      const field = new B2cDropdownField(
        [
          ['true', 'true'],
          ['false', 'false'],
        ],
        'true',
        'Value',
      );
      field.setExpressionEntry(typeExpressionFrom);
      initShadow(this).appendField(asField(field), EXPR_VALUE_FIELD);
    },
  },
  [EXPR_SHADOW_TYPE.ref]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      const field = new B2cSymbolRefField(null, { kinds: 'variables' });
      field.setExpressionEntry(typeExpressionFrom);
      initShadow(this).appendField(asField(field), EXPR_VALUE_FIELD);
    },
  },
  [EXPR_SHADOW_TYPE.tokens]: {
    ...SHADOW_MIXIN,
    init(this: ExprShadowBlock): void {
      const field = new B2cExprField({
        editor: slotInlineEditor,
        problems: () => shownProblems(this),
      });
      initShadow(this)
        .appendField(asField(field), EXPR_TEXT_FIELD)
        .appendField(new Blockly.FieldLabel('(draft)', B2C_CSS_CLASS.draft), DRAFT_FIELD);
      renderTokens(this);
    },
  },
};

/** Registers the expression shadow block types. Idempotent. */
export function registerExpressionShadows(): void {
  for (const [type, definition] of Object.entries(DEFINITIONS)) {
    if (!Object.hasOwn(Blockly.Blocks, type)) {
      Blockly.Blocks[type] = definition;
    }
  }
}
