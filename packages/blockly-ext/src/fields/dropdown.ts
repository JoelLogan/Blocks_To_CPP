/**
 * `b2c_dropdown`: one of the catalog's `[label, value]` options. The value is stored; the label is
 * shown (docs/spec/03-block-language.md §3.11.1).
 */
import * as Blockly from 'blockly/core';

import { optionOffered } from './option-filter';
import { B2cOptionsFieldBase, isOptionList, type OptionPair } from './options-base';

/** Options of a dropdown field. */
export interface DropdownFieldConfig {
  /** The choices, as [label, value] pairs. */
  readonly options: readonly OptionPair[];
  /** The initial value (the first option when absent). */
  readonly value?: string;
  /** The accessible name of the open menu. */
  readonly ariaLabel?: string;
}

/**
 * The value of the *Type an expression…* item an expression slot's menu starts with
 * (docs/plans/m3-contracts/expr-slots.md §2.2). It is never a value: choosing it opens the slot's
 * expression editor.
 */
export const TYPE_EXPRESSION_VALUE = '\u0000b2c-type-expression';

/** The label of the *Type an expression…* item. */
export const TYPE_EXPRESSION_LABEL = 'Type an expression…';

/** A fixed-choice field. */
export class B2cDropdownField extends B2cOptionsFieldBase {
  /** What *Type an expression…* does, when the menu offers it. */
  private expressionEntry: ((field: B2cDropdownField) => void) | null = null;

  constructor(options: readonly OptionPair[], value: string | null = null, ariaLabel = 'Choices') {
    super(options, value, ariaLabel);
  }

  /**
   * Starts the menu with *Type an expression…*, which calls `open` instead of choosing a value
   * (an expression slot's keyword shadow), or with `null` takes the item away. A block in the
   * toolbox's flyout never offers it.
   */
  setExpressionEntry(open: ((field: B2cDropdownField) => void) | null): void {
    this.expressionEntry = open;
  }

  /** *Type an expression…* opens the expression editor; everything else as the base accepts. */
  protected override doClassValidation_(newValue?: unknown): string | null {
    if (newValue === TYPE_EXPRESSION_VALUE) {
      this.expressionEntry?.(this);
      return null;
    }
    return super.doClassValidation_(newValue);
  }

  /**
   * The options the menu lists: those the editor's mode and the block's chosen variable offer
   * (./option-filter.ts), and always the current value; every option when none would be left.
   */
  override getOptions(useCache?: boolean): Blockly.MenuOption[] {
    const all = super.getOptions(useCache);
    const block = this.getSourceBlock();
    const name = this.name;
    if (block === null || name === undefined) {
      return all;
    }
    const current = this.getValue();
    const offered = all.filter(
      (option) =>
        typeof option[1] !== 'string' ||
        option[1] === current ||
        optionOffered(block, name, option[1]),
    );
    const listed = offered.length > 0 ? offered : all;
    return this.expressionEntry === null || block.isInFlyout
      ? listed
      : [
          [TYPE_EXPRESSION_LABEL, TYPE_EXPRESSION_VALUE],
          Blockly.FieldDropdown.SEPARATOR,
          ...listed,
        ];
  }

  /**
   * Builds the field from a block definition: `{type: 'b2c_dropdown', options: [[label, value], …],
   * value?}`.
   *
   * @throws TypeError when `options` is not a non-empty list of text pairs.
   */
  static override fromJson(
    options: Blockly.FieldConfig & {
      readonly options?: unknown;
      readonly value?: unknown;
      readonly ariaLabel?: unknown;
    },
  ): B2cDropdownField {
    if (!isOptionList(options.options)) {
      throw new TypeError(
        'b2c_dropdown needs "options": a non-empty list of [label, value] text pairs.',
      );
    }
    return new this(
      options.options,
      typeof options.value === 'string' ? options.value : null,
      typeof options.ariaLabel === 'string' ? options.ariaLabel : undefined,
    );
  }
}
