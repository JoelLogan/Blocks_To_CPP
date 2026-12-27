/**
 * The Quick Insert editor plugin (docs/spec/03-block-language.md §3.14,
 * docs/plans/m3-contracts/w4-editor-tools.md §2.4): `Ctrl+Space` on the canvas, or *Insert a
 * block…* in the canvas's and a block's menu, opens Quick Insert for the place the keyboard cursor
 * or the selection is at; `Ctrl+F` on the canvas, or *Search blocks…* in its menu, opens toolbox
 * search. It reads the toolbox's blocks and symbols
 * (../toolbox/plugin.ts, `toolboxContentsContext`), so it offers what the toolbox offers, and a
 * typed line is read by the editor's compiler core (`CoreWasm.quickLine`, ./line.ts) with the
 * symbols visible where the block goes.
 *
 * Blockly's shortcut and menu registries are global: the items are registered while at least one
 * editor is attached, and an item acts on the canvas it was used on.
 */
import type { SymbolInfo } from '@blocks2cpp/b2c-core-wasm';
import { getEditorServices, slotNamespaces } from '@blocks2cpp/blockly-ext';
import * as Blockly from 'blockly/core';

import type { EditorContext, EditorPlugin } from '../../app/editor-types';
import { searchEntries } from '../search';
import { toolboxContentsContext } from '../toolbox/plugin';
import { currentTarget } from './insert';
import type { LineScope, ReadLine } from './line';
import { closeQuickInsert, openQuickInsert, quickInsertSession } from './store';
import { openToolboxSearch } from './toolboxSearchStore';

/** The names of the shortcuts and menu items. */
export const QUICK_INSERT_IDS = {
  shortcut: 'b2c_quick_insert',
  searchShortcut: 'b2c_toolbox_search',
  canvasMenu: 'b2c_quick_insert_canvas',
  blockMenu: 'b2c_quick_insert_block',
  searchMenu: 'b2c_toolbox_search_canvas',
} as const;

/** The text of the menu items. */
export const QUICK_INSERT_MENU_TEXT = 'Insert a block…';
/** The text of the canvas menu's item that opens toolbox search. */
export const TOOLBOX_SEARCH_MENU_TEXT = 'Search blocks…';

/** The popup's widest, in pixels (26rem and the canvas's margin, quickInsert.css). */
const POPUP_WIDTH = 26 * 16 + 16;

/** The canvases with the plugin attached, with their editor's context. */
const attached = new Map<Blockly.WorkspaceSvg, EditorContext>();

/** Whether Quick Insert may open on `workspace` now: no drag, no field editor or menu open. */
function mayOpen(workspace: Blockly.WorkspaceSvg): boolean {
  return (
    attached.has(workspace) &&
    !workspace.isReadOnly() &&
    !workspace.isDragging() &&
    !Blockly.getFocusManager().ephemeralFocusTaken()
  );
}

/** The canvas a key was pressed on (its own, or its flyout's target). */
function mainOf(workspace: Blockly.WorkspaceSvg | undefined): Blockly.WorkspaceSvg | null {
  if (workspace === undefined) {
    return null;
  }
  const main = workspace.isFlyout ? workspace.targetWorkspace : workspace;
  return main !== null && attached.has(main) ? main : null;
}

/** Where the popup opens: below the selected block, when it is on screen, in canvas pixels. */
function anchorOf(
  workspace: Blockly.WorkspaceSvg,
  block: Blockly.BlockSvg | null,
): { x: number; y: number } | null {
  if (block === null) {
    return null;
  }
  try {
    const host = workspace.getInjectionDiv().getBoundingClientRect();
    const box = block.getSvgRoot().getBoundingClientRect();
    // Kept inside the canvas: the popup is at most 26rem wide and needs room for a few results.
    const x = Math.min(Math.max(0, box.left - host.left), Math.max(0, host.width - POPUP_WIDTH));
    const y = Math.min(Math.max(0, box.bottom - host.top + 4), Math.max(0, host.height - 200));
    return { x, y };
  } catch {
    return null;
  }
}

/** Opens Quick Insert on `workspace` for its cursor or selection; whether it opened. */
export function openQuickInsertOn(workspace: Blockly.WorkspaceSvg): boolean {
  const context = toolboxContentsContext(workspace);
  if (context === null || !mayOpen(workspace)) {
    return false;
  }
  const target = currentTarget(workspace);
  const at = target.selected ?? target.connection?.getSourceBlock() ?? null;
  const visible = at === null ? null : context.symbols.symbolsAt(at.id, null);
  const active = context.activeModuleId();
  const all = context.symbols.allSymbols();
  // A line goes after the selected block, so what that block declares is visible to it too.
  const declared = at === null ? [] : all.filter((symbol) => symbol.declBlock === at.id);
  const symbols: readonly SymbolInfo[] =
    visible === null
      ? all.filter((symbol) => symbol.module === active)
      : [
          ...visible,
          ...declared.filter((symbol) => !visible.some((seen) => seen.id === symbol.id)),
        ];
  openQuickInsert({
    workspace,
    target,
    entries: searchEntries(context),
    scope: lineScope(symbols, at?.id ?? null, context.mode?.() ?? null),
    read: lineReader(workspace),
    symbols: context.symbols,
    anchor: anchorOf(workspace, at instanceof Blockly.BlockSvg ? at : null),
  });
  return true;
}

/**
 * What a typed line is lexed with: `symbols`, whether standard names are visible at the block
 * `blockId` (the slot services' answer, as for a slot there), and where definitions are.
 */
function lineScope(
  symbols: readonly SymbolInfo[],
  blockId: string | null,
  mode: LineScope['mode'],
): LineScope {
  let services: ReturnType<typeof getEditorServices>['slots'];
  try {
    services = getEditorServices().slots;
  } catch {
    services = undefined;
  }
  let stdVisible: boolean;
  try {
    stdVisible = services?.stdVisible?.(blockId ?? '', '') === true;
  } catch {
    stdVisible = false;
  }
  return {
    symbols,
    stdVisible,
    mode,
    ...slotNamespaces(blockId ?? ''),
    ...(services?.namespaceOf === undefined
      ? {}
      : {
          namespaceOf: (id: string) => {
            try {
              return services.namespaceOf?.(id) ?? null;
            } catch {
              return null;
            }
          },
        }),
  };
}

/** The core's `quickLine` of the editor of `workspace`, asked for the core each time. */
function lineReader(workspace: Blockly.WorkspaceSvg): ReadLine {
  return (request) => {
    const core = attached.get(workspace)?.core() ?? null;
    if (core === null) {
      return null;
    }
    try {
      return core.quickLine(request);
    } catch (error: unknown) {
      console.warn('The core could not read the Quick Insert line', error);
      return null;
    }
  };
}

function register(): void {
  const { KeyCodes } = Blockly.utils;
  const registry = Blockly.ShortcutRegistry.registry;
  const ctrl = (code: number) => registry.createSerializedKey(code, [KeyCodes.CTRL]);
  const shortcuts: Blockly.ShortcutRegistry.KeyboardShortcut[] = [
    {
      name: QUICK_INSERT_IDS.shortcut,
      keyCodes: [ctrl(KeyCodes.SPACE)],
      preconditionFn: (workspace) => {
        const main = mainOf(workspace);
        return main !== null && mayOpen(main);
      },
      callback: (workspace, event) => {
        const main = mainOf(workspace);
        if (main === null || !openQuickInsertOn(main)) {
          return false;
        }
        event.preventDefault();
        return true;
      },
    },
    {
      name: QUICK_INSERT_IDS.searchShortcut,
      keyCodes: [ctrl(KeyCodes.F)],
      preconditionFn: (workspace) => {
        const main = mainOf(workspace);
        return main !== null && mayOpen(main);
      },
      callback: (workspace, event) => {
        const main = mainOf(workspace);
        if (main === null) {
          return false;
        }
        openToolboxSearch(main);
        event.preventDefault();
        return true;
      },
    },
  ];
  for (const shortcut of shortcuts) {
    if (registry.getRegistry()[shortcut.name] !== undefined) {
      registry.unregister(shortcut.name);
    }
    registry.register(shortcut);
  }
  const menus = Blockly.ContextMenuRegistry.registry;
  const items: Blockly.ContextMenuRegistry.RegistryItem[] = [
    {
      id: QUICK_INSERT_IDS.canvasMenu,
      scopeType: Blockly.ContextMenuRegistry.ScopeType.WORKSPACE,
      displayText: QUICK_INSERT_MENU_TEXT,
      weight: -1,
      preconditionFn: (scope) =>
        scope.workspace !== undefined && mayOpen(scope.workspace) ? 'enabled' : 'hidden',
      callback: (scope) => {
        if (scope.workspace !== undefined) {
          openQuickInsertOn(scope.workspace);
        }
      },
    },
    {
      id: QUICK_INSERT_IDS.searchMenu,
      scopeType: Blockly.ContextMenuRegistry.ScopeType.WORKSPACE,
      displayText: TOOLBOX_SEARCH_MENU_TEXT,
      weight: -1,
      preconditionFn: (scope) =>
        scope.workspace !== undefined && mayOpen(scope.workspace) ? 'enabled' : 'hidden',
      callback: (scope) => {
        if (scope.workspace !== undefined) {
          openToolboxSearch(scope.workspace);
        }
      },
    },
    {
      id: QUICK_INSERT_IDS.blockMenu,
      scopeType: Blockly.ContextMenuRegistry.ScopeType.BLOCK,
      displayText: QUICK_INSERT_MENU_TEXT,
      weight: -1,
      preconditionFn: (scope) => {
        const block = scope.block;
        return block instanceof Blockly.BlockSvg &&
          !block.isInFlyout &&
          !block.isShadow() &&
          mayOpen(block.workspace)
          ? 'enabled'
          : 'hidden';
      },
      callback: (scope) => {
        const block = scope.block;
        if (block instanceof Blockly.BlockSvg) {
          Blockly.common.setSelected(block);
          openQuickInsertOn(block.workspace);
        }
      },
    },
  ];
  for (const item of items) {
    if (menus.getItem(item.id) !== null) {
      menus.unregister(item.id);
    }
    menus.register(item);
  }
}

function unregister(): void {
  const registry = Blockly.ShortcutRegistry.registry;
  for (const name of [QUICK_INSERT_IDS.shortcut, QUICK_INSERT_IDS.searchShortcut]) {
    if (registry.getRegistry()[name] !== undefined) {
      registry.unregister(name);
    }
  }
  const menus = Blockly.ContextMenuRegistry.registry;
  for (const id of [
    QUICK_INSERT_IDS.canvasMenu,
    QUICK_INSERT_IDS.blockMenu,
    QUICK_INSERT_IDS.searchMenu,
  ]) {
    if (menus.getItem(id) !== null) {
      menus.unregister(id);
    }
  }
}

/** The Quick Insert plugin (attach it after the toolbox, whose blocks it offers). */
export const quickInsertPlugin: EditorPlugin = {
  name: 'quick-insert',
  attach(context: EditorContext): () => void {
    const { workspace } = context;
    if (attached.size === 0) {
      register();
    }
    attached.set(workspace, context);
    return () => {
      attached.delete(workspace);
      if (quickInsertSession()?.workspace === workspace) {
        closeQuickInsert();
      }
      if (attached.size === 0) {
        unregister();
      }
    };
  },
};
