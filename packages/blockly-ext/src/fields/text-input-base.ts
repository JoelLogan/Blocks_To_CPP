/**
 * The common base of the text-entry fields (name, number, text, expression). It keeps Blockly's
 * inline editor (an `<input>` in Blockly's widget div, created with the DOM API, never from HTML)
 * and adds:
 *
 * - two levels of rules: a value set by code (loading a project, undo, paste) only has to follow
 *   the project text rules, so every loadable value round-trips unchanged; text typed in the editor
 *   must also follow the field's stricter entry rule;
 * - display through {@link visibleInvisibles}, so invisible characters show as `⟨U+200B⟩` in the
 *   block (the stored value is unchanged);
 * - an accessible name on the editor's `<input>`;
 * - an optional inline editor that takes the typing over ({@link InlineEditor}): the expression
 *   slots' editor (docs/plans/m3-contracts/expr-slots.md §2.2), which the expression shadows' fields
 *   open instead of editing their own value. It seeds the input, reads every keystroke, and
 *   commits (or, after Escape, drops) the edit when the editor closes.
 *
 * Values are rendered by Blockly as SVG text nodes only (docs/security/custom-field-review-checklist.md).
 */
import * as Blockly from 'blockly/core';

import { isCleanFieldText, visibleInvisibles } from '../text';

/**
 * An editor that takes over a text field's input while it is open. The field keeps its value; the
 * editor decides what the edit changes, as one undo step, in {@link InlineEditor.finish}.
 */
export interface InlineEditor {
  /** The text the input opens with. */
  readonly initialText: string;
  /** The input exists (in Blockly's widget div `div`): label it, listen to it, decorate it. */
  attach(input: HTMLInputElement, div: HTMLElement): void;
  /**
   * The editor is shown, focused and its text selected (Blockly selects it all): an editor may
   * select less.
   */
  opened?(input: HTMLInputElement): void;
  /** A key went down in the input, before Blockly acts on it (Enter, Escape, Tab close the editor). */
  keyDown(event: KeyboardEvent): void;
  /** The editor has closed (after Blockly's own clean-up): commit or drop the edit. */
  finish(): void;
}

/** Makes the inline editor of a field each time it opens, or null to edit the field's own value. */
export type InlineEditorFactory = (field: B2cTextInputBase) => InlineEditor | null;

/** Options every text-entry field accepts. */
export interface TextEntryConfig extends Blockly.FieldTextInputConfig {
  /** The accessible name of the editor's input box. */
  readonly ariaLabel?: string;
  /** An editor that takes the typing over ({@link InlineEditor}). */
  readonly inlineEditor?: InlineEditorFactory;
}

/** The longest text shown in a block before it is cut with `…` (the stored value is unchanged). */
export const MAX_FIELD_DISPLAY_CHARS = 40;

/** A text-entry field whose value is a string. */
export abstract class B2cTextInputBase extends Blockly.FieldTextInput {
  /** The accessible name of the editor input. */
  protected ariaLabel = '';
  /** Makes the inline editor, when the field has one. */
  private inlineEditorFactory: InlineEditorFactory | null = null;
  /** The inline editor while it is open. */
  private inlineEditor: InlineEditor | null = null;

  /**
   * @param defaultAriaLabel - the input's accessible name when the config gives none.
   */
  protected constructor(value: string | null, defaultAriaLabel: string, config?: TextEntryConfig) {
    super(Blockly.Field.SKIP_SETUP);
    this.maxDisplayLength = MAX_FIELD_DISPLAY_CHARS;
    this.ariaLabel = defaultAriaLabel;
    if (config) {
      this.configure_(config);
    }
    if (value !== null) {
      this.setValue(value);
    }
  }

  protected override configure_(config: TextEntryConfig): void {
    super.configure_(config);
    if (typeof config.ariaLabel === 'string' && config.ariaLabel.length > 0) {
      this.ariaLabel = config.ariaLabel;
    }
    if (typeof config.inlineEditor === 'function') {
      this.inlineEditorFactory = config.inlineEditor;
    }
  }

  /**
   * The stricter rule for text the user types into the editor. Called only with text that already
   * follows the project text rules.
   */
  protected abstract acceptsEntry(text: string): boolean;

  /**
   * Accepts a string that follows the project text rules; while the editor is open the text must
   * also pass {@link acceptsEntry}. Anything else is refused (null) and the field keeps its value.
   */
  protected override doClassValidation_(newValue?: unknown): string | null {
    if (typeof newValue !== 'string' || !isCleanFieldText(newValue)) {
      return null;
    }
    if (this.isBeingEdited_ && this.inlineEditor === null && !this.acceptsEntry(newValue)) {
      return null;
    }
    return newValue;
  }

  /** While editing, the raw input (the input box covers the block text); otherwise the display text. */
  protected override getText_(): string | null {
    if (this.isBeingEdited_ && this.htmlInput_) {
      return this.htmlInput_.value;
    }
    return this.displayText(this.getValue() ?? '');
  }

  /** The text shown in the block for a value. Invisible characters become placeholders. */
  protected displayText(value: string): string {
    return visibleInvisibles(value, { lineBreaks: true });
  }

  /** The input opens with the inline editor's text, when there is one. */
  protected override getEditorText_(value: unknown): string {
    return this.inlineEditor?.initialText ?? super.getEditorText_(value);
  }

  /** With an inline editor, typing never changes the field's own value. */
  protected override getValueFromEditorText_(text: string): unknown {
    return this.inlineEditor === null ? super.getValueFromEditorText_(text) : this.getValue();
  }

  protected override widgetCreate_(): HTMLInputElement | HTMLTextAreaElement {
    this.inlineEditor = this.inlineEditorFactory?.(this) ?? null;
    const input = super.widgetCreate_();
    input.setAttribute('aria-label', this.ariaLabel);
    input.setAttribute('autocomplete', 'off');
    const div = Blockly.WidgetDiv.getDiv();
    if (this.inlineEditor !== null && input instanceof HTMLInputElement && div !== null) {
      this.inlineEditor.attach(input, div);
    }
    return input;
  }

  protected override showEditor_(
    e?: Event,
    quietInput?: boolean,
    manageEphemeralFocus?: boolean,
  ): void {
    super.showEditor_(e, quietInput, manageEphemeralFocus);
    const input = this.editorInput();
    if (input !== null && quietInput !== true) {
      this.inlineEditor?.opened?.(input);
    }
  }

  protected override onHtmlInputKeyDown_(event: KeyboardEvent): void {
    const editor = this.inlineEditor;
    editor?.keyDown(event);
    super.onHtmlInputKeyDown_(event);
    // Tab ends an expression edit also when there is no next text field to go to.
    if (editor !== null && event.key === 'Tab' && this.isBeingEdited_) {
      Blockly.WidgetDiv.hideIfOwner(this);
    }
  }

  protected override widgetDispose_(): void {
    const editor = this.inlineEditor;
    super.widgetDispose_();
    this.inlineEditor = null;
    editor?.finish();
  }

  /** The input box, while the editor is open. */
  editorInput(): HTMLInputElement | null {
    return this.isBeingEdited_ && this.htmlInput_ instanceof HTMLInputElement
      ? this.htmlInput_
      : null;
  }

  /**
   * Widens the editor's box when what is typed no longer fits in it, without drawing the block
   * again (an inline editor's, per keystroke): the box then reaches past the field until
   * {@link refreshEditor} draws the field to fit.
   */
  growEditor(): void {
    const input = this.editorInput();
    const div = Blockly.WidgetDiv.getDiv();
    if (input === null || div === null) {
      return;
    }
    const overflow = input.scrollWidth - input.clientWidth;
    const width = Number.parseFloat(div.style.width);
    if (overflow > 0 && Number.isFinite(width)) {
      div.style.width = `${String(width + overflow)}px`;
    }
  }

  /** Draws the field again for what is typed and fits the editor box to it (an inline editor's). */
  refreshEditor(): void {
    this.forceRerender();
    if (this.isBeingEdited_) {
      this.resizeEditor_();
    }
  }
}
