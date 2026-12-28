import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';

import '../panels.css';
import { visibleInvisibles } from '../shared/invisibles';
import { SeverityLabel } from '../shared/severity';
import {
  DEFAULT_PROBLEM_SORT,
  hasRawText,
  MAX_PROBLEM_ROWS,
  nextSort,
  PROBLEM_COLUMN_TITLES,
  PROBLEM_COLUMNS,
  problemSummary,
  sortProblems,
  type ProblemItem,
  type ProblemSort,
} from './problems';

export type { ProblemItem } from './problems';

/** The most characters of a compiler message shown; the rest is summarised. */
export const MAX_RAW_DISPLAY_CHARS = 64 * 1024;

/**
 * What *Learn more* does, as its tooltip and accessible description (04 §4.4): it leaves the app
 * for the web browser, so it says so before it is pressed; the `↗` beside it says so at a glance.
 */
const LEARN_MORE_DESCRIPTION = 'Opens the diagnostics reference in your web browser';

/** A row's quick fix, as the panel offers it (docs/plans/m3-contracts/w4-editor-tools.md §2.5). */
export interface ProblemFix {
  /** What it does: `Create variable “score”`. */
  readonly title: string;
  /** Makes the change (one undo step); whether it did. */
  apply(): boolean;
}

/** The props of {@link ProblemsPanel}. */
export interface ProblemsPanelProps {
  /** The live and build diagnostics, already merged. */
  items: readonly ProblemItem[];
  /** The person activated a row (click or Enter): select and centre its block. */
  onActivate: (item: ProblemItem) => void;
  /** The person revealed a row's C++ compiler message. */
  onShowRaw: (item: ProblemItem) => void;
  /** The person asked for the diagnostics reference (it opens in the web browser). */
  onLearnMore: () => void;
  /**
   * The quick fix of a row, or its fixes when it has several (one per candidate of `B2C-E0216`), or
   * `null` (none by default).
   */
  fixOf?: (item: ProblemItem) => ProblemFix | readonly ProblemFix[] | null;
  /**
   * Whether a row offers *Copy bug report…* (a generator bug, 07 §7.5.3), shown with its
   * compiler message; none by default.
   */
  reportsBug?: (item: ProblemItem) => boolean;
  /** The person asked to copy a bug report for a row. */
  onCopyBugReport?: (item: ProblemItem) => void;
}

/** The grid's columns: the sortable ones, then the details column. */
const COLUMN_COUNT = PROBLEM_COLUMNS.length + 1;
const DETAILS_COLUMN = PROBLEM_COLUMNS.length;
/** How many rows Page Up and Page Down move. */
const PAGE_ROWS = 10;

/** A cell of the grid: row 0 is the header row, rows 1… are the shown items. */
interface CellPosition {
  readonly row: number;
  readonly col: number;
}

/**
 * The Problems tab (docs/spec/04-user-interface.md §4.4): every diagnostic of the live preview and
 * the last build in a sortable grid with severity (icon and word), message, module, block path and
 * code. It follows the ARIA grid pattern: one Tab stop, arrow keys between cells, Home and End,
 * Ctrl+Home and Ctrl+End, Page Up and Page Down; Enter or a click activates a row. Compiler, linker
 * and toolchain rows can reveal the original compiler text, and a generator bug's row then offers
 * *Copy bug report…* in its message cell: F2 there moves into it, Escape back to the cell (the
 * grid's widget-in-a-cell keys), so the grid keeps its one Tab stop. A row with a quick fix offers it in its *Details* cell (*Fix: …*); a row with several shows each, the first as the
 * cell's control and the others as its widgets, which F2 reaches from it, the arrow keys move
 * between and Escape leaves. *Learn
 * more* opens the diagnostics reference in the web browser, and says so.
 */
export function ProblemsPanel({
  items,
  onActivate,
  onShowRaw,
  onLearnMore,
  fixOf,
  reportsBug,
  onCopyBugReport,
}: ProblemsPanelProps) {
  const [sort, setSort] = useState<ProblemSort>(DEFAULT_PROBLEM_SORT);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const [focus, setFocus] = useState<CellPosition>({ row: 1, col: 0 });
  const targets = useRef(new Map<string, HTMLElement>());
  /** The *Copy bug report…* button of each row that shows one, by the row's key. */
  const reportButtons = useRef(new Map<string, HTMLButtonElement>());
  const moveFocus = useRef(false);
  const baseId = useId();

  const sorted = useMemo(() => sortProblems(items, sort), [items, sort]);
  const shown = sorted.slice(0, MAX_PROBLEM_ROWS);
  const active: CellPosition = {
    row: Math.min(focus.row, shown.length),
    col: Math.min(focus.col, COLUMN_COUNT - 1),
  };

  useEffect(() => {
    if (moveFocus.current) {
      moveFocus.current = false;
      targets.current.get(cellKey(active))?.focus();
    }
  });

  const register = (position: CellPosition) => (element: HTMLElement | null) => {
    const key = cellKey(position);
    if (element === null) {
      targets.current.delete(key);
    } else {
      targets.current.set(key, element);
    }
  };

  const tabIndex = (position: CellPosition) =>
    position.row === active.row && position.col === active.col ? 0 : -1;

  const onCellKeyDown = (event: KeyboardEvent, position: CellPosition, item?: ProblemItem) => {
    const next = navigate(event, position, shown.length);
    if (next !== null) {
      event.preventDefault();
      moveFocus.current = true;
      setFocus(next);
      return;
    }
    if (event.key === 'Enter' && item !== undefined && event.target === event.currentTarget) {
      event.preventDefault();
      onActivate(item);
      return;
    }
    // Into the widget of the message cell: its *Copy bug report…*.
    const report = item === undefined ? undefined : reportButtons.current.get(item.key);
    if (event.key === 'F2' && report !== undefined && event.target === event.currentTarget) {
      event.preventDefault();
      report.focus();
    }
  };

  const activate = (item: ProblemItem, position: CellPosition) => {
    setFocus(position);
    onActivate(item);
  };

  const toggleRaw = (item: ProblemItem) => {
    const willShow = !expanded.has(item.key);
    setExpanded((current) => {
      const next = new Set(current);
      if (willShow) {
        next.add(item.key);
      } else {
        next.delete(item.key);
      }
      return next;
    });
    if (willShow) {
      onShowRaw(item);
    }
  };

  const truncated = sorted.length > shown.length;

  return (
    <div className="b2c-panel b2c-problems-panel" data-testid="problems-panel">
      <div className="b2c-panel-bar">
        <span data-testid="problems-summary">{problemSummary(items)}</span>
        <span className="b2c-panel-status">
          <button type="button" title={LEARN_MORE_DESCRIPTION} onClick={onLearnMore}>
            Learn more <span aria-hidden="true">↗</span>
          </button>
        </span>
      </div>
      {items.length === 0 ? (
        <p className="b2c-panel-empty">No problems. Errors and warnings will appear here.</p>
      ) : (
        <div className="b2c-problems-scroll">
          <div
            className="b2c-problems-grid"
            role="grid"
            aria-label="Problems"
            {...(truncated ? { 'aria-rowcount': sorted.length + 1 } : {})}
          >
            <div className="b2c-problems-head" role="rowgroup">
              <div className="b2c-problems-row" role="row">
                {PROBLEM_COLUMNS.map((column, col) => {
                  const position = { row: 0, col };
                  return (
                    <div
                      key={column}
                      className="b2c-problems-cell"
                      role="columnheader"
                      {...(sort.column === column ? { 'aria-sort': sort.direction } : {})}
                    >
                      <button
                        type="button"
                        ref={register(position)}
                        tabIndex={tabIndex(position)}
                        onClick={() => {
                          setFocus(position);
                          setSort((current) => nextSort(current, column));
                        }}
                        onKeyDown={(event) => {
                          onCellKeyDown(event, position);
                        }}
                      >
                        {PROBLEM_COLUMN_TITLES[column]}
                        <span aria-hidden="true">{sortArrow(sort, column)}</span>
                      </button>
                    </div>
                  );
                })}
                <div
                  className="b2c-problems-cell"
                  role="columnheader"
                  ref={register({ row: 0, col: DETAILS_COLUMN })}
                  tabIndex={tabIndex({ row: 0, col: DETAILS_COLUMN })}
                  onKeyDown={(event) => {
                    onCellKeyDown(event, { row: 0, col: DETAILS_COLUMN });
                  }}
                >
                  Details
                </div>
              </div>
            </div>
            <div className="b2c-problems-body" role="rowgroup">
              {shown.map((item, index) => {
                const row = index + 1;
                const rawId = `${baseId}-raw-${String(index)}`;
                const showRaw = expanded.has(item.key) && hasRawText(item.diagnostic);
                const cell = (col: number) => {
                  const position = { row, col };
                  return {
                    className: 'b2c-problems-cell',
                    role: 'gridcell',
                    ref: register(position),
                    tabIndex: tabIndex(position),
                    onClick: () => {
                      activate(item, position);
                    },
                    onKeyDown: (event: KeyboardEvent) => {
                      onCellKeyDown(event, position, item);
                    },
                  } as const;
                };
                const { diagnostic } = item;
                const offered = item.stale ? null : (fixOf?.(item) ?? null);
                const fixes: readonly ProblemFix[] =
                  offered === null ? [] : 'apply' in offered ? [offered] : offered;
                const fix = fixes[0] ?? null;
                const more = fixes.slice(1);
                return (
                  <div
                    key={item.key}
                    role="row"
                    className={
                      item.stale ? 'b2c-problems-row b2c-problems-stale' : 'b2c-problems-row'
                    }
                    data-testid="problem-row"
                    {...(truncated ? { 'aria-rowindex': row + 1 } : {})}
                  >
                    <div {...cell(0)}>
                      <SeverityLabel severity={diagnostic.severity} />
                    </div>
                    <div {...cell(1)}>
                      {visibleInvisibles(diagnostic.message)}
                      {item.stale && (
                        <span className="b2c-problems-stale-note"> (from the last build)</span>
                      )}
                      {showRaw && (
                        <pre id={rawId} className="b2c-problems-raw">
                          {rawForDisplay(diagnostic.raw ?? '')}
                        </pre>
                      )}
                      {showRaw && onCopyBugReport !== undefined && reportsBug?.(item) === true && (
                        <button
                          type="button"
                          className="b2c-problems-report"
                          tabIndex={-1}
                          ref={(element) => {
                            if (element === null) {
                              reportButtons.current.delete(item.key);
                            } else {
                              reportButtons.current.set(item.key, element);
                            }
                          }}
                          onClick={(event) => {
                            event.stopPropagation();
                            onCopyBugReport(item);
                          }}
                          onKeyDown={(event) => {
                            if (event.key === 'Escape') {
                              event.preventDefault();
                              event.stopPropagation();
                              targets.current.get(cellKey({ row, col: 1 }))?.focus();
                            }
                          }}
                        >
                          Copy bug report…
                        </button>
                      )}
                    </div>
                    <div {...cell(2)}>{visibleInvisibles(item.modulePath)}</div>
                    <div {...cell(3)}>{visibleInvisibles(item.blockPath)}</div>
                    <div {...cell(4)} className="b2c-problems-cell b2c-problems-code">
                      {visibleInvisibles(diagnostic.code)}
                    </div>
                    {fix !== null ? (
                      <div className="b2c-problems-cell" role="gridcell">
                        <button
                          type="button"
                          className="b2c-problems-fix"
                          ref={register({ row, col: DETAILS_COLUMN })}
                          tabIndex={tabIndex({ row, col: DETAILS_COLUMN })}
                          onClick={(event) => {
                            event.stopPropagation();
                            setFocus({ row, col: DETAILS_COLUMN });
                            fix.apply();
                          }}
                          onKeyDown={(event) => {
                            // Into the cell's other fixes, as F2 reaches a message cell's widget.
                            const next = event.currentTarget.nextElementSibling;
                            if (event.key === 'F2' && next instanceof HTMLElement) {
                              event.preventDefault();
                              next.focus();
                              return;
                            }
                            onCellKeyDown(event, { row, col: DETAILS_COLUMN });
                          }}
                        >
                          {`Fix: ${fix.title}`}
                        </button>
                        {more.map((other, index) => (
                          <button
                            key={`${String(index)}:${other.title}`}
                            type="button"
                            className="b2c-problems-fix"
                            tabIndex={-1}
                            onClick={(event) => {
                              event.stopPropagation();
                              setFocus({ row, col: DETAILS_COLUMN });
                              other.apply();
                            }}
                            onKeyDown={(event) => {
                              const here = event.currentTarget;
                              const to =
                                event.key === 'ArrowRight' || event.key === 'ArrowDown'
                                  ? here.nextElementSibling
                                  : event.key === 'ArrowLeft' || event.key === 'ArrowUp'
                                    ? here.previousElementSibling
                                    : event.key === 'Escape'
                                      ? here.parentElement?.firstElementChild
                                      : null;
                              if (to instanceof HTMLElement) {
                                event.preventDefault();
                                event.stopPropagation();
                                to.focus();
                              } else if (event.key !== 'Enter' && event.key !== ' ') {
                                event.stopPropagation();
                              }
                            }}
                          >
                            {`Fix: ${other.title}`}
                          </button>
                        ))}
                      </div>
                    ) : hasRawText(diagnostic) ? (
                      <div className="b2c-problems-cell" role="gridcell">
                        <button
                          type="button"
                          ref={register({ row, col: DETAILS_COLUMN })}
                          tabIndex={tabIndex({ row, col: DETAILS_COLUMN })}
                          aria-expanded={showRaw}
                          {...(showRaw ? { 'aria-controls': rawId } : {})}
                          onClick={(event) => {
                            event.stopPropagation();
                            setFocus({ row, col: DETAILS_COLUMN });
                            toggleRaw(item);
                          }}
                          onKeyDown={(event) => {
                            onCellKeyDown(event, { row, col: DETAILS_COLUMN });
                          }}
                        >
                          {showRaw ? 'Hide C++ compiler message' : 'Show C++ compiler message'}
                        </button>
                      </div>
                    ) : (
                      <div {...cell(DETAILS_COLUMN)} />
                    )}
                  </div>
                );
              })}
            </div>
          </div>
          {truncated && (
            <p className="b2c-panel-empty">
              Showing the first {MAX_PROBLEM_ROWS.toLocaleString('en-US')} of{' '}
              {sorted.length.toLocaleString('en-US')} problems.
            </p>
          )}
        </div>
      )}
    </div>
  );
}

function cellKey(position: CellPosition): string {
  return `${String(position.row)}:${String(position.col)}`;
}

/** The arrow shown after the sorted column's heading (the state itself is in `aria-sort`). */
function sortArrow(sort: ProblemSort, column: string): string {
  if (sort.column !== column) {
    return '';
  }
  return sort.direction === 'ascending' ? ' ▲' : ' ▼';
}

/** Where a grid navigation key moves focus from `from`, or `null` for any other key. */
function navigate(event: KeyboardEvent, from: CellPosition, rows: number): CellPosition | null {
  const lastRow = rows;
  const lastCol = COLUMN_COUNT - 1;
  const ctrl = event.ctrlKey || event.metaKey;
  switch (event.key) {
    case 'ArrowRight':
      return { row: from.row, col: Math.min(from.col + 1, lastCol) };
    case 'ArrowLeft':
      return { row: from.row, col: Math.max(from.col - 1, 0) };
    case 'ArrowDown':
      return { row: Math.min(from.row + 1, lastRow), col: from.col };
    case 'ArrowUp':
      return { row: Math.max(from.row - 1, 0), col: from.col };
    case 'PageDown':
      return { row: Math.min(from.row + PAGE_ROWS, lastRow), col: from.col };
    case 'PageUp':
      return { row: Math.max(from.row - PAGE_ROWS, 0), col: from.col };
    case 'Home':
      return ctrl ? { row: 0, col: 0 } : { row: from.row, col: 0 };
    case 'End':
      return ctrl ? { row: lastRow, col: lastCol } : { row: from.row, col: lastCol };
    default:
      return null;
  }
}

/** Compiler text for display: hidden characters made visible, very long text shortened. */
function rawForDisplay(raw: string): string {
  const visible = visibleInvisibles(raw);
  if (visible.length <= MAX_RAW_DISPLAY_CHARS) {
    return visible;
  }
  const rest = visible.length - MAX_RAW_DISPLAY_CHARS;
  return `${visible.slice(0, MAX_RAW_DISPLAY_CHARS)}\n… (${rest.toLocaleString('en-US')} more characters)`;
}
