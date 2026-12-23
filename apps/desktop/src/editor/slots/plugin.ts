/**
 * The slots editor plugin (docs/plans/m3-contracts/expr-slots.md §2.3): the block menu's items
 * *Expand into blocks* (./expand.ts) and *Collapse to text* (./collapse.ts).
 *
 * - **Which slot.** A right click on a slot opens the menu of the block the slot is in (Blockly
 *   gives a shadow's clicks to its block); *Expand into blocks* then acts on the slot clicked. From
 *   the keyboard, the block menu's key (`Ctrl+Enter`) on a slot, or on its field, opens the same
 *   menu for that slot (04 §4.7), with the first item highlighted, as Blockly opens every menu.
 * - **Which block.** *Collapse to text* acts on the block whose menu it is.
 * - Each item is shown only where it applies, and each acts as one undo step.
 *
 * Blockly's menu and shortcut registries are global: the items and the key are registered while at
 * least one editor is attached, and act on the canvas their menu was opened on.
 */
import { isExprShadowType } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import type { EditorContext, EditorPlugin } from '../../app/editor-types';
import { canCollapse, collapseBlock } from './collapse';
import { canExpand, expandSlot, slotPlace } from './expand';

/** The ID of the block menu's item *Expand into blocks*. */
export const EXPAND_MENU_ID = 'b2c_slot_expand';
/** The ID of the block menu's item *Collapse to text*. */
export const COLLAPSE_MENU_ID = 'b2c_slot_collapse';
/** The words of the two items. */
export const EXPAND_TEXT = 'Expand into blocks';
export const COLLAPSE_TEXT = 'Collapse to text';
/** The name of the key that opens a slot's block menu. */
export const SLOT_MENU_SHORTCUT = 'b2c_slot_menu';

/**
 * The slot whose block's menu is being opened: set by a right click on it or the menu key on it,
 * cleared by any other pointer press or menu key.
 */
let menuSlot: Blockly.Block | null = null;

/** The slot *Expand* acts on in the menu of `block`: the slot itself, or its slot clicked. */
function slotFor(block: Blockly.Block | undefined): Blockly.Block | null {
  if (block === undefined || block.isDeadOrDying()) {
    return null;
  }
  if (slotPlace(block) !== null) {
    return block;
  }
  const slot = menuSlot;
  return slot !== null && !slot.isDeadOrDying() && slot.getParent() === block ? slot : null;
}

/** The innermost block an event's target is part of, on `workspace`. */
function blockAt(
  workspace: Blockly.WorkspaceSvg,
  target: EventTarget | null,
): Blockly.Block | null {
  let element = target instanceof Element ? target : null;
  while (element !== null) {
    const id = element.getAttribute('data-id');
    if (id !== null) {
      const block = workspace.getBlockById(id);
      if (block !== null) {
        return block;
      }
    }
    element = element.parentElement;
  }
  return null;
}

/** The slot the keyboard focus is on (its shadow, or a field of it), or null. */
function focusedSlot(workspace: Blockly.WorkspaceSvg): Blockly.Block | null {
  const node = Blockly.getFocusManager().getFocusedNode();
  const block =
    node instanceof Blockly.Field
      ? node.getSourceBlock()
      : node instanceof Blockly.BlockSvg
        ? node
        : null;
  return block !== null &&
    block.workspace === workspace &&
    !block.isInFlyout &&
    block.isShadow() &&
    isExprShadowType(block.type)
    ? block
    : null;
}

const expandItem: Blockly.ContextMenuRegistry.RegistryItem = {
  id: EXPAND_MENU_ID,
  scopeType: Blockly.ContextMenuRegistry.ScopeType.BLOCK,
  weight: -1,
  displayText: EXPAND_TEXT,
  preconditionFn: (scope) => {
    const slot = slotFor(scope.block);
    return slot !== null && canExpand(slot) ? 'enabled' : 'hidden';
  },
  callback: (scope) => {
    const slot = slotFor(scope.block);
    if (slot !== null) {
      expandSlot(slot);
    }
  },
};

const collapseItem: Blockly.ContextMenuRegistry.RegistryItem = {
  id: COLLAPSE_MENU_ID,
  scopeType: Blockly.ContextMenuRegistry.ScopeType.BLOCK,
  weight: -0.9,
  displayText: COLLAPSE_TEXT,
  preconditionFn: (scope) => {
    const block = scope.block;
    return block !== undefined && slotPlace(block) === null && canCollapse(block)
      ? 'enabled'
      : 'hidden';
  },
  callback: (scope) => {
    if (scope.block !== undefined) {
      collapseBlock(scope.block);
    }
  },
};

/** `Ctrl+Enter` on a slot: the menu of the block it is in, for that slot. */
const slotMenuShortcut: Blockly.ShortcutRegistry.KeyboardShortcut = {
  name: SLOT_MENU_SHORTCUT,
  allowCollision: true,
  preconditionFn: (workspace) => !workspace.isDragging(),
  callback: (workspace, event) => {
    const slot = focusedSlot(workspace);
    menuSlot = slot;
    const parent = slot?.getParent() ?? null;
    if (!(parent instanceof Blockly.BlockSvg)) {
      // Blockly's own key opens the menu of what has the focus.
      return false;
    }
    parent.showContextMenu(event);
    Blockly.ContextMenu.getMenu()?.highlightNext();
    return true;
  },
  keyCodes: [
    Blockly.ShortcutRegistry.registry.createSerializedKey(Blockly.utils.KeyCodes.ENTER, [
      Blockly.utils.KeyCodes.CTRL_CMD,
    ]),
  ],
};

let attached = 0;

function register(): void {
  const menus = Blockly.ContextMenuRegistry.registry;
  for (const item of [expandItem, collapseItem]) {
    if (menus.getItem(item.id) !== null) {
      menus.unregister(item.id);
    }
    menus.register(item);
  }
  const shortcuts = Blockly.ShortcutRegistry.registry;
  if (SLOT_MENU_SHORTCUT in shortcuts.getRegistry()) {
    shortcuts.unregister(SLOT_MENU_SHORTCUT);
  }
  shortcuts.register(slotMenuShortcut);
}

function unregister(): void {
  const menus = Blockly.ContextMenuRegistry.registry;
  for (const id of [EXPAND_MENU_ID, COLLAPSE_MENU_ID]) {
    if (menus.getItem(id) !== null) {
      menus.unregister(id);
    }
  }
  const shortcuts = Blockly.ShortcutRegistry.registry;
  if (SLOT_MENU_SHORTCUT in shortcuts.getRegistry()) {
    shortcuts.unregister(SLOT_MENU_SHORTCUT);
  }
  menuSlot = null;
}

/** The slots plugin. */
export const slotsPlugin: EditorPlugin = {
  name: 'slots',
  attach(context: EditorContext): () => void {
    const { workspace } = context;
    if (attached === 0) {
      register();
    }
    attached += 1;
    // Before Blockly's own handler (capture): which slot a right click is on.
    const onPointerDown = (event: PointerEvent): void => {
      const block = event.button === 2 ? blockAt(workspace, event.target) : null;
      menuSlot = block !== null && slotPlace(block) !== null ? block : null;
    };
    const svg = workspace.getParentSvg();
    svg.addEventListener('pointerdown', onPointerDown, true);
    return () => {
      svg.removeEventListener('pointerdown', onPointerDown, true);
      attached -= 1;
      if (attached === 0) {
        unregister();
      }
    };
  },
};
