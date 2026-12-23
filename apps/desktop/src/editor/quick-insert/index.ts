/** Quick Insert and toolbox search (docs/plans/m3-contracts/w4-editor-tools.md §2.4). */
export {
  currentTarget,
  focusBody,
  insertBlock,
  type InsertTarget,
  type Inserted,
  type InsertedAt,
} from './insert';
export {
  MAX_LINE_CHARS,
  looksLikeStatement,
  readLine,
  type LineAnswer,
  type LineScope,
  type ReadLine,
} from './line';
export {
  QUICK_INSERT_IDS,
  QUICK_INSERT_MENU_TEXT,
  TOOLBOX_SEARCH_MENU_TEXT,
  openQuickInsertOn,
  quickInsertPlugin,
} from './plugin';
export { QuickInsert } from './QuickInsert';
export {
  closeQuickInsert,
  openQuickInsert,
  quickInsertSession,
  subscribeQuickInsert,
  type QuickInsertSession,
} from './store';
export { SEARCH_DELAY_MS, ToolboxSearch } from './ToolboxSearch';
export {
  closeToolboxSearch,
  openToolboxSearch,
  subscribeToolboxSearch,
  toolboxSearchOpen,
} from './toolboxSearchStore';
