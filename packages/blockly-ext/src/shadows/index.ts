/** Internal expression shadows for value inputs (docs/spec/03-block-language.md §3.4, M2). */
export { registerExpressionShadows, type ExprShadowBlock } from './register';
export {
  ANNOUNCE_DELAY_MS,
  SLOT_EDIT_EVENT,
  SLOT_VALUE_EVENT,
  SlotEditEvent,
  TYPING_PAUSE_MS,
  SlotValueEvent,
  applySlotValue,
  editorLabel,
  openSlotEditor,
  setSlotTokens,
  slotLexScope,
  type SlotValue,
} from './edit';
export { DRAFT_FIELD, MAX_TOOLTIP_CHARS } from './render';
export {
  ExprShadowError,
  exprShadowState,
  getSlotProblems,
  getTokenHighlight,
  isExprShadowExtra,
  readExprShadow,
  refreshSymbolNames,
  setSlotProblems,
  setTokenHighlight,
} from './state';
export {
  MAX_EXPR_TOKENS,
  TOKEN_KINDS,
  copyTokens,
  isTokenJson,
  isTokenList,
  tokenDisplay,
  tokensDisplay,
  tokensEqual,
  type TokenKind,
} from './tokens';
export {
  EXPR_SHADOW_TYPE,
  EXPR_VALUE_FIELD,
  isExprShadowType,
  type ExprShadowExtra,
  type ExprShadowType,
  type ExprShadowValue,
  type TokenRange,
} from './types';
