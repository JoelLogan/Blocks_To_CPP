/**
 * Typing in expression slots (docs/plans/m3-contracts/expr-slots.md): the lexer that turns typed
 * text into a slot's tokens, the closed table of library names, and the text and token ranges of
 * stored tokens. The Rust parser behind `CoreWasm.slotParse` checks what the lexer makes.
 */
export {
  AMBIGUOUS_NAME_CODE,
  CPP_KEYWORDS,
  MAX_LINE_CHARS,
  MAX_SLOT_CHARS,
  OPERATORS,
  ambiguousNameMessage,
  lexSlot,
  nameCandidates,
  qualifiedSpelling,
  type Ambiguity,
  type LexMode,
  type LexScope,
  type Lexed,
  type NameCandidate,
} from './lex';
export {
  LIBRARY_FUNCTIONS,
  LIBRARY_MEMBERS,
  LIBRARY_TYPES,
  isLibraryMember,
  isLibraryName,
  type LibraryEntry,
} from './library';
export { slotText, tokenRangeSpan, type SlotText } from './spans';
