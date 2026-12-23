/**
 * The Quick Insert popup (docs/spec/03-block-language.md §3.14,
 * docs/plans/m3-contracts/w4-editor-tools.md §2.4): a search box over the blocks the toolbox
 * offers, in the ARIA combobox pattern (the box keeps the focus, Up and Down move the active
 * result, Enter inserts it, Escape closes, a polite status says how many results there are). A
 * typed line that reads as a statement (`int x = 5`, docs/plans/m3-contracts/expr-slots.md §2.4) is
 * the first result; one that looks like a statement but gives no block is explained above the
 * results, with the part it is about marked in the typed text and the message the box's
 * description, while the search results stay. The keyboard cursor goes into the body of an
 * inserted *if* or loop. Rendered over the canvas; texts are React text, never HTML.
 */
import * as Blockly from 'blockly/core';
import { useEffect, useId, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import { announceOn } from '../keyboard/plugin';
import { MAX_RESULTS, searchBlocks } from '../search';
import { focusBody, insertBlock } from './insert';
import { looksLikeStatement, readLine } from './line';
import { closeQuickInsert, quickInsertSession, subscribeQuickInsert } from './store';
import type { B2cBlockInfo } from '../toolbox/presets';
import './quickInsert.css';

/** One result: what it inserts and what it reads. */
interface Result {
  readonly item: B2cBlockInfo;
  readonly title: string;
  readonly detail: string;
  /** What is announced once it is inserted: *Inserted “…”*. */
  readonly name: string;
  /** The statement input the keyboard cursor goes into, for a typed *if* or loop. */
  readonly body?: string | null;
}

/** Why a typed line gives no block: the message, and the typed text cut around its part. */
interface Reason {
  readonly message: string;
  readonly before: string;
  readonly marked: string;
  readonly after: string;
}

/** The open Quick Insert of the canvas `workspace`, if any (see the module comment). */
export function QuickInsert({ workspace }: { readonly workspace: Blockly.WorkspaceSvg }) {
  const session = useSyncExternalStore(subscribeQuickInsert, quickInsertSession);
  const shown = session !== null && session.workspace === workspace ? session : null;
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const [message, setMessage] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const baseId = useId();

  useEffect(() => {
    if (shown !== null) {
      setQuery('');
      setActive(0);
      setMessage(null);
      input.current?.focus();
    }
  }, [shown]);

  const line = useMemo(
    () => (shown === null ? null : readLine(query, shown.scope, shown.read)),
    [shown, query],
  );

  const results: Result[] = useMemo(() => {
    if (shown === null) {
      return [];
    }
    const out: Result[] = [];
    if (line?.ok === true) {
      out.push({
        item: line.item,
        title: query.trim(),
        detail: `Insert “${line.title}”`,
        name: line.title,
        body: line.body,
      });
    }
    for (const entry of searchBlocks(shown.entries, query, MAX_RESULTS)) {
      out.push({ item: entry.item, title: entry.title, detail: entry.category, name: entry.title });
    }
    return out;
  }, [shown, query, line]);

  const reason: Reason | null =
    line !== null && !line.ok && looksLikeStatement(query)
      ? {
          message: line.message,
          before: query.slice(0, line.span[0]),
          marked: query.slice(line.span[0], line.span[1]),
          after: query.slice(line.span[1]),
        }
      : null;

  if (shown === null) {
    return null;
  }

  const close = (returnFocus: boolean): void => {
    closeQuickInsert();
    if (returnFocus) {
      try {
        Blockly.getFocusManager().focusTree(workspace);
      } catch {
        // The canvas is gone; nothing to give the focus back to.
      }
    }
  };

  const insert = (result: Result | undefined): void => {
    if (result === undefined) {
      return;
    }
    const inserted = insertBlock(workspace, result.item, shown.target, shown.symbols);
    if (inserted === null) {
      setMessage('The block could not be inserted here.');
      return;
    }
    close(false);
    if (result.body !== undefined && result.body !== null) {
      focusBody(inserted.block, result.body);
    }
    announceOn(workspace, `Inserted “${result.name}”`);
  };

  const listId = `${baseId}-list`;
  const reasonId = `${baseId}-reason`;
  const optionId = (index: number) => `${baseId}-option-${String(index)}`;
  const activeIndex = Math.min(active, Math.max(0, results.length - 1));
  const note = message;
  const status =
    query.trim() === ''
      ? 'Type a block’s name or a line of C++.'
      : results.length === 1
        ? '1 result'
        : `${results.length.toLocaleString('en-US')} results`;
  const style =
    shown.anchor === null
      ? undefined
      : { left: `${String(shown.anchor.x)}px`, top: `${String(shown.anchor.y)}px` };

  return (
    <div
      className="quick-insert"
      role="dialog"
      aria-label="Quick Insert"
      data-testid="quick-insert"
      style={style}
    >
      <input
        ref={input}
        className="quick-insert-search"
        type="text"
        role="combobox"
        aria-label="Insert a block"
        aria-expanded={results.length > 0}
        aria-controls={listId}
        aria-autocomplete="list"
        {...(results.length > 0 ? { 'aria-activedescendant': optionId(activeIndex) } : {})}
        {...(reason === null ? {} : { 'aria-describedby': reasonId })}
        autoComplete="off"
        spellCheck={false}
        placeholder="Type a block or a line, such as int x = 5"
        value={query}
        onBlur={(event) => {
          // Leaving the popup closes it; a click on a result keeps the focus here.
          const popup = event.currentTarget.parentElement;
          if (popup !== null && !popup.contains(event.relatedTarget)) {
            close(false);
          }
        }}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
          setMessage(null);
        }}
        onKeyDown={(event) => {
          switch (event.key) {
            case 'ArrowDown':
              setActive(Math.min(activeIndex + 1, results.length - 1));
              break;
            case 'ArrowUp':
              setActive(Math.max(activeIndex - 1, 0));
              break;
            case 'Enter':
              insert(results[activeIndex]);
              break;
            case 'Escape':
              close(true);
              break;
            default:
              return;
          }
          event.preventDefault();
          event.stopPropagation();
        }}
      />
      {reason !== null && (
        <div id={reasonId} className="quick-insert-reason" data-testid="quick-insert-reason">
          <p className="quick-insert-line">
            {reason.before}
            <mark className="quick-insert-mark">
              {reason.marked === '' ? '\u00a0' : reason.marked}
            </mark>
            {reason.after}
          </p>
          <p className="quick-insert-message">{reason.message}</p>
        </div>
      )}
      <div id={listId} role="listbox" aria-label="Blocks" className="quick-insert-list">
        {results.map((result, index) => (
          <div
            key={`${String(index)}-${result.title}`}
            id={optionId(index)}
            role="option"
            aria-selected={index === activeIndex}
            className="quick-insert-option"
            tabIndex={-1}
            onPointerDown={(event) => {
              event.preventDefault();
            }}
            onClick={() => {
              insert(result);
            }}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                insert(result);
              }
            }}
          >
            <span className="quick-insert-title">{result.title}</span>
            <span className="quick-insert-detail">{result.detail}</span>
          </div>
        ))}
      </div>
      {note !== null && <p className="quick-insert-note">{note}</p>}
      <div role="status" aria-live="polite" className="quick-insert-status">
        {status}
      </div>
    </div>
  );
}
