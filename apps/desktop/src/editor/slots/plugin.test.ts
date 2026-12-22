/**
 * The slots plugin (docs/plans/m3-contracts/expr-slots.md §2.3, §6): *Expand into blocks* in the
 * menu of the block a right-clicked slot is in, and from the keyboard with the block menu's key on
 * a slot; *Collapse to text* in a value block's menu; both chosen from the keyboard; the
 * registration's life; and axe on the menu.
 */
import type { CoreWasm, InputValue, SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import { readExprShadow, resetEditorServices } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { expectNoAxeViolations } from '../../test/axe';
import { EDITOR_PLUGINS } from '../../app/editorPlugins';
import {
  eventsDelivered,
  focused,
  keyboardEditor,
  press,
  type KeyboardEditor,
} from '../keyboard/testing';
import { FLYOUT_TEST_TIMEOUT_MS, realCoreOrSkip, setUpToolboxBlocks } from '../toolbox/testing';
import { expandSlot } from './expand';
import {
  COLLAPSE_MENU_ID,
  COLLAPSE_TEXT,
  EXPAND_MENU_ID,
  EXPAND_TEXT,
  SLOT_MENU_SHORTCUT,
  slotsPlugin,
} from './plugin';
import {
  PRINT_ID,
  T,
  installSlotServices,
  loadSlotDocument,
  slotDocument,
  slotSymbols,
} from './testing';

// The keyboard editor shows the toolbox's flyout of every catalog block (toolbox/testing.ts).
vi.setConfig({ testTimeout: FLYOUT_TEST_TIMEOUT_MS });

const core: CoreWasm | null = await realCoreOrSkip();
let symbols: readonly SymbolInfo[] = [];

beforeAll(() => {
  setUpToolboxBlocks();
  if (core !== null) {
    symbols = slotSymbols(core);
  }
});

const editors: KeyboardEditor[] = [];

afterEach(() => {
  for (const editor of editors.splice(0)) {
    editor.dispose();
  }
  Blockly.ContextMenu.hide();
  resetEditorServices();
  Blockly.keyboardNavigationController.setIsActive(false);
});

const { num, op, ref } = T;
const PRODUCT: InputValue = {
  expr: [ref('s_a'), op('*'), op('('), ref('s_b'), op('+'), num('1'), op(')')],
};

/** An editor with the slots plugin, showing {@link slotDocument} with `item` in its *print*. */
function open(item: InputValue = PRODUCT): KeyboardEditor & { print: Blockly.BlockSvg } {
  if (core === null) {
    throw new Error('no core');
  }
  const editor = keyboardEditor({
    document: loadSlotDocument(core, slotDocument(item)),
    plugins: [slotsPlugin],
  });
  editors.push(editor);
  installSlotServices(core, symbols);
  return { ...editor, print: editor.block(PRINT_ID) };
}

/** The labels of the open context menu's items. */
function menuLabels(): string[] {
  const menu = Blockly.WidgetDiv.getDiv();
  return [...(menu?.querySelectorAll('[role="menuitem"]') ?? [])].map((item) => item.textContent);
}

/** The words of a menu option. */
function labelOf(option: { readonly text?: string | HTMLElement }): string {
  return typeof option.text === 'string' ? option.text : (option.text?.textContent ?? '');
}

/** The words of the items a block's menu would show (Blockly's registry, as its menu asks). */
function itemsOf(block: Blockly.BlockSvg): string[] {
  return Blockly.ContextMenuRegistry.registry
    .getContextMenuOptions({ block, focusedNode: block }, new Event('contextmenu'))
    .map(labelOf);
}

/** A right button press on `element`, as the pointer starts a right click. */
function rightPress(element: Element): void {
  element.dispatchEvent(
    new PointerEvent('pointerdown', { button: 2, bubbles: true, cancelable: true }),
  );
}

/** The slot's shadow of the print. */
function slotOf(print: Blockly.BlockSvg): Blockly.BlockSvg {
  const shadow = print.getInputTargetBlock('ITEM0');
  if (!(shadow instanceof Blockly.BlockSvg)) {
    throw new Error('no slot');
  }
  return shadow;
}

describe.skipIf(core === null)('the slots plugin', () => {
  it('is in the editor’s plugins, after the quick fixes and before the keyboard', () => {
    const names = EDITOR_PLUGINS.map((plugin) => plugin.name);
    expect(names).toContain('slots');
    expect(names.indexOf('slots')).toBeGreaterThan(names.indexOf('quick-fixes'));
    expect(names.indexOf('slots')).toBeLessThan(names.indexOf('keyboard'));
  });

  it('registers its items and key while an editor is attached', () => {
    const registered = () => ({
      expand: Blockly.ContextMenuRegistry.registry.getItem(EXPAND_MENU_ID) !== null,
      collapse: Blockly.ContextMenuRegistry.registry.getItem(COLLAPSE_MENU_ID) !== null,
      key: SLOT_MENU_SHORTCUT in Blockly.ShortcutRegistry.registry.getRegistry(),
    });
    expect(registered()).toEqual({ expand: false, collapse: false, key: false });
    const first = open();
    const second = open();
    expect(registered()).toEqual({ expand: true, collapse: true, key: true });
    first.dispose();
    expect(registered()).toEqual({ expand: true, collapse: true, key: true });
    second.dispose();
    expect(registered()).toEqual({ expand: false, collapse: false, key: false });
    // Blockly's own block menu key is still there.
    expect(Blockly.ShortcutRegistry.registry.getRegistry()['menu']).toBeDefined();
  });

  it('offers Expand into blocks in the menu of the block a right-clicked slot is in', () => {
    const { print } = open();
    expect(itemsOf(print)).not.toContain(EXPAND_TEXT);
    rightPress(slotOf(print).getSvgRoot());
    expect(itemsOf(print)).toContain(EXPAND_TEXT);
    // A right click elsewhere forgets the slot.
    rightPress(print.getSvgRoot());
    expect(itemsOf(print)).not.toContain(EXPAND_TEXT);
  });

  it('opens the block’s menu for a slot with Ctrl+Enter, and Expand is chosen with Enter', async () => {
    const { workspace, print } = open();
    const blocksBefore = workspace.getAllBlocks(false).filter((block) => !block.isShadow()).length;
    const shadow = slotOf(print);
    const field = shadow.getField('EXPR');
    Blockly.getFocusManager().focusNode(field ?? shadow);
    press('Enter', { ctrlKey: true });
    expect(menuLabels()).toContain(EXPAND_TEXT);
    expect(menuLabels()).not.toContain(COLLAPSE_TEXT);
    // Blockly's menu writes `aria-selected` on every `menuitem` (its MenuItem, in every block menu,
    // not something these items add), which ARIA does not allow there.
    await expectNoAxeViolations(Blockly.WidgetDiv.getDiv() ?? document.body, {
      skipRules: ['aria-allowed-attr'],
    });
    // The first item is highlighted; Expand comes first, after any quick fix.
    const items = [...(Blockly.WidgetDiv.getDiv()?.querySelectorAll('[role="menuitem"]') ?? [])];
    const expand = items.find((item) => item.textContent === EXPAND_TEXT);
    expect(expand?.classList.contains('blocklyMenuItemHighlight')).toBe(true);
    press('Enter');
    await eventsDelivered();
    const root = print.getInputTargetBlock('ITEM0');
    expect(root?.type).toBe('math.arithmetic');
    expect(focused()).toBe(root);
    // The print, the product and the sum.
    expect(workspace.getAllBlocks(false).filter((block) => !block.isShadow()).length).toBe(
      blocksBefore + 2,
    );
  });

  it('offers Collapse to text in a value block’s menu, from the keyboard too', async () => {
    const { print } = open();
    rightPress(slotOf(print).getSvgRoot());
    expect(itemsOf(print)).toContain(EXPAND_TEXT);
    expandSlot(slotOf(print));
    const root = print.getInputTargetBlock('ITEM0');
    if (!(root instanceof Blockly.BlockSvg)) {
      throw new Error('not expanded');
    }
    expect(itemsOf(root)).toContain(COLLAPSE_TEXT);
    expect(itemsOf(root)).not.toContain(EXPAND_TEXT);
    // Ctrl+Enter on the block is Blockly's own key: the block's menu.
    Blockly.getFocusManager().focusNode(root);
    press('Enter', { ctrlKey: true });
    expect(menuLabels()).toContain(COLLAPSE_TEXT);
    const items = [...(Blockly.WidgetDiv.getDiv()?.querySelectorAll('[role="menuitem"]') ?? [])];
    const collapse = items.find((item) => item.textContent === COLLAPSE_TEXT);
    while (
      !(collapse?.classList.contains('blocklyMenuItemHighlight') ?? true) &&
      menuLabels().length > 0
    ) {
      press('ArrowDown');
    }
    press('Enter');
    await eventsDelivered();
    const shadow = print.getInputTargetBlock('ITEM0');
    expect(shadow === null ? null : readExprShadow(shadow)?.tokens).toEqual(PRODUCT.expr);
  });

  it('leaves Blockly’s key to a block that is not a slot', () => {
    const { print } = open({ expr: [num('5')] });
    Blockly.getFocusManager().focusNode(print);
    press('Enter', { ctrlKey: true });
    // The print's own menu: no slot was chosen.
    expect(menuLabels().length).toBeGreaterThan(0);
    expect(menuLabels()).not.toContain(EXPAND_TEXT);
  });
});
