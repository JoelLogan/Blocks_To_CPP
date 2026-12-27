/**
 * Typing into expression slots in the real webview (docs/plans/m3-contracts/expr-slots.md §7,
 * R13b), at the default window size, 1024 × 768 and 800 × 560:
 *
 * - **Typing.** `score * 2 + bonus` typed into a *print*'s text slot (its editor opens on the
 *   literal, `"hi"`) gives `std::cout << score * 2 + bonus` in the C++ panel.
 * - **A misspelt name.** `scroe * 2` typed into the same slot is kept as a draft: `scroe` is
 *   underlined, Problems lists `B2C-E0441`, and its *Fix: Use “score”* puts `score` in its place.
 * - **Undo.** One Ctrl+Z takes each edit away (the fix, then each typed edit), and Ctrl+Y puts them
 *   back.
 * - **Drafts are kept.** Saved and opened again, the draft `scroe * 2` shows as typed.
 * - **Expand and Collapse** (R13c), at the default size and 800 × 560. *Expand into blocks* on the
 *   slot `a * (b + 1)` (its block's menu, opened with a right click on the slot) gives two blocks,
 *   *Collapse to text* on the outer one (its menu, opened from the keyboard with Ctrl+Enter) gives
 *   `a * (b + 1)` back, each item chosen with the arrow keys and Enter; one Ctrl+Z each takes them
 *   away again, and the C++ panel shows the same code throughout.
 * - **Quick Insert's statements** (R13d), read by the core's `quick_line`. With a *create* block
 *   selected, `Ctrl+Space` and `for (int i = 0; i < 10; ++i)` offer *for i*, and Enter puts *for i
 *   from 0 to 10* after it with the keyboard cursor in its body; `Ctrl+Space` there and
 *   `v.push_back(3)` put *add 3 to v* in that body; `x = = 1` gives no block but says why, with
 *   the second `=` marked and the box described by the reason, and `while (` says why too while
 *   its search results stay.
 * - **A name that several entities share** (R13g, `B2C-E0216`). In the example textbook_grades
 *   (Textbook style, and its own `max`), `max(1, 2)` typed into a *print*'s slot is kept as typed
 *   and underlined, Problems lists `B2C-E0216`, *Fix: Use “std::max”* puts `std::max` in, one
 *   Ctrl+Z takes it away, and *Fix: Use “::max”* puts the program's `max` in.
 *
 * Every key is pressed as a person presses it; what the canvas holds is read from the test hook's
 * document.
 */
import path from 'node:path';

import { By, Key, Origin, type WebDriver } from 'selenium-webdriver';
import { describe, expect, it } from 'vitest';

import {
  type BlockNode,
  moduleNodes,
  NodeIds,
  onlyTopBlock,
  statementsOf,
} from '../../support/bdm';
import type { WindowSize } from '../../support/env';
import {
  currentDocument,
  fieldOf,
  foldCodePanel,
  grabPointOf,
  showProblems,
  waitForDelivery,
  waitForErrors,
} from '../../support/editor';
import { clickMiddle, middleOf, testIdText, textContent } from '../../support/ui';
import { sleep, waitFor } from '../../support/wait';
import { clickBlock, waitForSelected } from './lib/editor';
import { type FlowApp, startFlow } from './lib/launch';
import {
  copyExample,
  declare,
  newEmptyProject,
  openFromStartPage,
  waitForWrite,
} from './lib/project';
import { chooseMenuItem, pressCtrl, UI_TIMEOUT_MS, waitForTestId } from './lib/ui';

const SCORE = 'sym_e2e_score';
const BONUS = 'sym_e2e_bonus';
const A = 'sym_e2e_a';
const B = 'sym_e2e_b';
const V = 'sym_e2e_v';
const X = 'sym_e2e_x';
/** The *print* of `Count: ` in the example textbook_grades. */
const COUNT_PRINT = 'b038';

/** The window sizes the flow runs at: the default one, then the two small ones of §7. */
const SIZES: readonly { readonly name: string; readonly size: WindowSize | null }[] = [
  { name: 'the default size', size: null },
  { name: '1024 × 768', size: { width: 1024, height: 768 } },
  { name: '800 × 560', size: { width: 800, height: 560 } },
];

/** What input `input` of block `id` holds now, from the canvas. */
async function inputOf(app: FlowApp, id: string, input: string): Promise<unknown> {
  return moduleNodes(await currentDocument(app)).find((node: BlockNode) => node.id === id)
    ?.inputs?.[input];
}

/** Waits until input `input` of block `id` holds `expected` (compared as JSON). */
function waitForInput(
  app: FlowApp,
  id: string,
  input: string,
  expected: unknown,
  what: string,
): Promise<true> {
  return waitFor(
    async () =>
      JSON.stringify(await inputOf(app, id, input)) === JSON.stringify(expected) ? true : null,
    {
      timeout: UI_TIMEOUT_MS,
      message: async () =>
        `${what} (input ${input} of ${id} holds ${JSON.stringify(await inputOf(app, id, input))})`,
    },
  );
}

/** Opens the editor of the slot's field `field`, replaces its text with `text`, and presses Enter. */
async function typeIntoSlot(
  app: FlowApp,
  id: string,
  input: string,
  field: string,
  text: string,
): Promise<void> {
  const { driver } = app;
  await clickMiddle(driver, await fieldOf(app, id, field, input));
  await waitFor(
    async () =>
      (await driver.findElements(By.css('.blocklyWidgetDiv input.b2c-expr-input'))).length > 0,
    { timeout: UI_TIMEOUT_MS, message: 'the expression editor' },
  );
  await driver
    .actions({ async: true })
    .keyDown(Key.CONTROL)
    .sendKeys('a')
    .keyUp(Key.CONTROL)
    .sendKeys(text)
    .sendKeys(Key.ENTER)
    .perform();
  await waitFor(
    async () => (await driver.findElements(By.css('.blocklyWidgetDiv input'))).length === 0,
    { timeout: UI_TIMEOUT_MS, message: 'the expression editor to close' },
  );
}

/** Runs in the webview: the text of the error-underlined tokens of a field (`arguments[0]`). */
const UNDERLINED_SCRIPT = `
  return [...arguments[0].querySelectorAll('tspan.b2c-tok-error')].map((span) => span.textContent);
`;

/** The tokens of the slot's field that are underlined as errors. */
async function underlined(app: FlowApp, id: string, input: string): Promise<string[]> {
  const field = await app.hook.fieldElement(id, 'EXPR', input);
  return field === null ? [] : app.driver.executeScript<string[]>(UNDERLINED_SCRIPT, field);
}

/** Clicks Problems' *Fix: …* button `title`. */
async function clickFix(driver: WebDriver, title: string): Promise<void> {
  await showProblems(driver);
  const fix = await waitFor(
    async () => {
      for (const button of await driver.findElements(
        By.css('[data-testid="problems-panel"] button'),
      )) {
        if ((await textContent(driver, button)) === title) {
          return button;
        }
      }
      return null;
    },
    { timeout: 15_000, message: `${title} in Problems` },
  );
  await fix.click();
}

/** The most items a block's menu has (its arrow keys stop at the last). */
const MAX_MENU_ITEMS = 20;

/** The text of the block menu's highlighted item, or null while none is. */
async function highlighted(driver: WebDriver): Promise<string | null> {
  const items = await driver.findElements(
    By.css('.blocklyWidgetDiv [role="menuitem"].blocklyMenuItemHighlight'),
  );
  const [item] = items;
  return item === undefined ? null : textContent(driver, item);
}

/**
 * Chooses the block menu's item `label` from the keyboard, as §6 asks of the items: the arrow keys
 * move to it and Enter chooses it. (Blockly's menu takes a pointer's click only from the pointer
 * that opened it, and the test driver's clicks come from a new one.)
 */
async function chooseBlockMenuItem(driver: WebDriver, label: string): Promise<void> {
  await waitFor(
    async () => {
      for (const item of await driver.findElements(By.css('.blocklyWidgetDiv [role="menuitem"]'))) {
        if ((await item.isDisplayed()) && (await textContent(driver, item)) === label) {
          return true;
        }
      }
      return null;
    },
    { timeout: UI_TIMEOUT_MS, message: `${label} in the block's menu` },
  );
  for (let step = 0; step < MAX_MENU_ITEMS && (await highlighted(driver)) !== label; step += 1) {
    await driver.actions({ async: true }).sendKeys(Key.ARROW_DOWN).perform();
  }
  expect(await highlighted(driver)).toBe(label);
  await driver.actions({ async: true }).sendKeys(Key.ENTER).perform();
}

/** How long the C++ must stay the same after a change: many times the preview's debounce. */
const STEADY_MS = 1_500;

/** Waits until the C++ panel shows `code`, and that it keeps showing it for a while. */
async function codeStays(app: FlowApp, code: string, what: string): Promise<void> {
  await waitForDelivery(app.driver);
  const until = Date.now() + STEADY_MS;
  while (Date.now() < until) {
    const now = await app.hook.code();
    if (now !== code) {
      throw new Error(`The C++ changed ${what}:\n${now}\n(it was:\n${code})`);
    }
    await sleep(100);
  }
}

/** The block input `input` of block `id` holds, or null for a slot. */
async function blockIn(app: FlowApp, id: string, input: string): Promise<BlockNode | null> {
  const value = await inputOf(app, id, input);
  return typeof value === 'object' && value !== null && 'block' in value
    ? (value as { block: BlockNode }).block
    : null;
}

/** Runs in the webview: the block whose connection has the keyboard focus, or null. */
const FOCUSED_CONNECTION_SCRIPT = `
  const focused = document.activeElement;
  return focused !== null && focused.classList.contains('blocklyHighlightedConnectionPath')
    ? (focused.closest('[data-id]')?.getAttribute('data-id') ?? null)
    : null;
`;

/** Opens Quick Insert with Ctrl+Space and waits for its box to have the focus. */
async function openQuickInsert(driver: WebDriver): Promise<void> {
  await pressCtrl(driver, ' ');
  await waitFor(
    async () => {
      const focused = await driver.switchTo().activeElement();
      return (await focused.getAttribute('aria-label')) === 'Insert a block';
    },
    { timeout: UI_TIMEOUT_MS, message: 'Quick Insert open with its box focused' },
  );
}

/** Types into Quick Insert's box, which has the focus. */
async function typeInQuickInsert(driver: WebDriver, ...keys: string[]): Promise<void> {
  await driver
    .switchTo()
    .activeElement()
    .sendKeys(...keys);
}

/** Waits for Quick Insert's first result to read `text`. */
async function waitForFirstOption(driver: WebDriver, text: string): Promise<void> {
  await waitFor(
    async () => {
      const [first] = await driver.findElements(
        By.css('[data-testid="quick-insert"] [role="option"]'),
      );
      return first !== undefined && (await textContent(driver, first)).includes(text);
    },
    { timeout: UI_TIMEOUT_MS, message: `${text} as the first result` },
  );
}

describe('Expression slots', () => {
  it.for(SIZES)(
    'take typed C++, keep a misspelt name as a draft that Use “score” fixes, at $name',
    { timeout: 300_000 },
    async ({ size: windowSize }, context) => {
      const flow = startFlow(context);
      const file = path.join(flow.folders.projects, 'Slots.b2c');
      const app = await flow.launch({
        dialogs: { saveAs: [file], open: [file] },
        ...(windowSize === null ? {} : { windowSize }),
      });
      const { driver } = app;
      const mainId = await newEmptyProject(app);
      await foldCodePanel(app);
      const ids = new NodeIds('slots');
      const show: BlockNode = {
        id: ids.next(),
        type: 'io.print',
        v: 1,
        extra: { itemCount: 1 },
        fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
        inputs: { ITEM0: { expr: [{ str: 'hi' }] } },
      };
      await app.hook.insertBlocks(mainId, 'BODY', [
        declare(ids, { sym: SCORE, name: 'score', type: 'int', value: { expr: [{ num: '3' }] } }),
        declare(ids, { sym: BONUS, name: 'bonus', type: 'int', value: { expr: [{ num: '1' }] } }),
        show,
      ]);
      await waitForErrors(app, 0);

      // (1) Typed into the text slot, an expression of the variables in scope.
      await typeIntoSlot(app, show.id, 'ITEM0', 'VALUE', 'score * 2 + bonus');
      const typed = {
        expr: [{ ref: SCORE }, { op: '*' }, { num: '2' }, { op: '+' }, { ref: BONUS }],
      };
      await waitForInput(app, show.id, 'ITEM0', typed, 'the typed expression');
      await waitFor(
        async () => (await app.hook.code()).includes('std::cout << score * 2 + bonus'),
        {
          timeout: UI_TIMEOUT_MS,
          message: async () =>
            `the expression in the C++ panel (it has:\n${await app.hook.code()})`,
        },
      );

      // (2) A misspelt name: a draft, underlined, B2C-E0441 in Problems, fixed by Use “score”.
      await typeIntoSlot(app, show.id, 'ITEM0', 'EXPR', 'scroe * 2');
      const draft = { expr: [{ text: 'scroe' }, { op: '*' }, { num: '2' }], draft: true };
      await waitForInput(app, show.id, 'ITEM0', draft, 'the draft');
      await waitForErrors(app, 1);
      const problems = await textContent(
        driver,
        await driver.findElement(By.css('[data-testid="problems-panel"]')),
      );
      expect(problems).toContain('B2C-E0441');
      await waitFor(
        async () => ((await underlined(app, show.id, 'ITEM0'))[0] === 'scroe' ? true : null),
        {
          timeout: UI_TIMEOUT_MS,
          message: 'scroe underlined in the slot',
        },
      );
      await clickFix(driver, 'Fix: Use “score”');
      const fixed = { expr: [{ ref: SCORE }, { op: '*' }, { num: '2' }] };
      await waitForInput(app, show.id, 'ITEM0', fixed, 'the fixed name');
      await waitForErrors(app, 0);

      // (3) One Ctrl+Z per edit: the fix, the draft, the first expression; Ctrl+Y again.
      await waitForDelivery(driver);
      await clickBlock(app, mainId);
      await pressCtrl(driver, 'z');
      await waitForInput(app, show.id, 'ITEM0', draft, 'the fix undone');
      await waitForDelivery(driver);
      await pressCtrl(driver, 'z');
      await waitForInput(app, show.id, 'ITEM0', typed, 'the draft undone');
      await waitForDelivery(driver);
      await pressCtrl(driver, 'z');
      await waitForInput(app, show.id, 'ITEM0', { expr: [{ str: 'hi' }] }, 'the expression undone');
      await waitForDelivery(driver);
      await pressCtrl(driver, 'y');
      await waitForInput(app, show.id, 'ITEM0', typed, 'the expression redone');
      await waitForDelivery(driver);
      await pressCtrl(driver, 'y');
      await waitForInput(app, show.id, 'ITEM0', draft, 'the draft redone');

      // (4) Saved and opened again, the draft keeps its text.
      await pressCtrl(driver, 's');
      await waitForWrite(file, null);
      await waitFor(async () => !(await testIdText(driver, 'project-name')).includes('•'), {
        timeout: UI_TIMEOUT_MS,
        message: 'the project saved',
      });
      await chooseMenuItem(driver, 'Close project');
      await waitForTestId(driver, 'start-page', true);
      await openFromStartPage(app);
      await waitForInput(app, show.id, 'ITEM0', draft, 'the draft after reopening');
      const field = await fieldOf(app, show.id, 'EXPR', 'ITEM0');
      expect(await textContent(driver, field)).toBe('scroe * 2');
    },
  );

  it.for(SIZES.filter((size) => size.size === null || size.size.width === 800))(
    'expand into blocks and collapse to text with the C++ unchanged, at $name',
    { timeout: 300_000 },
    async ({ size: windowSize }, context) => {
      const flow = startFlow(context);
      const app = await flow.launch(windowSize === null ? {} : { windowSize });
      const { driver } = app;
      const mainId = await newEmptyProject(app);
      // Room for the blocks; the C++ panel's code is the preview's, which the hook reads.
      await foldCodePanel(app);
      const ids = new NodeIds('expand');
      const product = {
        expr: [
          { ref: A },
          { op: '*' },
          { op: '(' },
          { ref: B },
          { op: '+' },
          { num: '1' },
          { op: ')' },
        ],
      };
      const show: BlockNode = {
        id: ids.next(),
        type: 'io.print',
        v: 1,
        extra: { itemCount: 1 },
        fields: { NEWLINE: true, SEP: 'none', STREAM: 'out' },
        inputs: { ITEM0: product },
      };
      await app.hook.insertBlocks(mainId, 'BODY', [
        declare(ids, { sym: A, name: 'a', type: 'int', value: { expr: [{ num: '3' }] } }),
        declare(ids, { sym: B, name: 'b', type: 'int', value: { expr: [{ num: '4' }] } }),
        show,
      ]);
      await waitForErrors(app, 0);
      const code = await waitFor(
        async () => {
          const now = await app.hook.code();
          return now.includes('std::cout << a * (b + 1)') ? now : null;
        },
        { timeout: UI_TIMEOUT_MS, message: 'the print in the C++ panel' },
      );

      // (1) Expand into blocks, from the menu a right click on the slot opens: two blocks.
      const slot = await fieldOf(app, show.id, 'EXPR', 'ITEM0');
      const { x, y } = await middleOf(driver, slot);
      await driver
        .actions({ async: true })
        .move({ x, y, origin: Origin.VIEWPORT })
        .contextClick()
        .perform();
      await chooseBlockMenuItem(driver, 'Expand into blocks');
      const times = await waitFor(() => blockIn(app, show.id, 'ITEM0'), {
        timeout: UI_TIMEOUT_MS,
        message: 'the expanded blocks',
      });
      expect(times.type).toBe('math.arithmetic');
      expect(times.fields?.['OP']).toBe('mul');
      expect(times.inputs?.['A']).toEqual({ expr: [{ ref: A }] });
      const plus = await blockIn(app, times.id, 'B');
      expect(plus?.type).toBe('math.arithmetic');
      expect(plus?.fields?.['OP']).toBe('add');
      expect(plus?.inputs).toEqual({ A: { expr: [{ ref: B }] }, B: { expr: [{ num: '1' }] } });
      await codeStays(app, code, 'after Expand');

      // (2) Collapse to text, from the block's menu opened with the keyboard: the slot again.
      await grabPointOf(app, times.id);
      await clickBlock(app, times.id);
      await waitForSelected(app, times.id);
      await driver
        .actions({ async: true })
        .keyDown(Key.CONTROL)
        .sendKeys(Key.ENTER)
        .keyUp(Key.CONTROL)
        .perform();
      await chooseBlockMenuItem(driver, 'Collapse to text');
      await waitForInput(app, show.id, 'ITEM0', product, 'the collapsed slot');
      await codeStays(app, code, 'after Collapse');

      // (3) One Ctrl+Z each: the blocks, then the slot as typed.
      await clickBlock(app, mainId);
      await pressCtrl(driver, 'z');
      await waitFor(
        async () =>
          (await blockIn(app, show.id, 'ITEM0'))?.type === 'math.arithmetic' ? true : null,
        {
          timeout: UI_TIMEOUT_MS,
          message: 'the collapse undone',
        },
      );
      await codeStays(app, code, 'after undoing Collapse');
      await waitForDelivery(driver);
      await pressCtrl(driver, 'z');
      await waitForInput(app, show.id, 'ITEM0', product, 'the expand undone');
      await codeStays(app, code, 'after undoing Expand');
    },
  );

  it(
    'read typed statements with Quick Insert, and say why a line gives no block',
    {
      timeout: 300_000,
    },
    async (context) => {
      const flow = startFlow(context);
      const app = await flow.launch();
      const { driver } = app;
      const mainId = await newEmptyProject(app);
      await foldCodePanel(app);
      const ids = new NodeIds('quick');
      const list: BlockNode = {
        id: ids.next(),
        type: 'var.declare',
        v: 1,
        fields: { CONST: false, NAME: { sym: V, name: 'v' }, TYPE: { 'std::vector': 'int' } },
      };
      const counter = declare(ids, {
        sym: X,
        name: 'x',
        type: 'int',
        value: { expr: [{ num: '0' }] },
      });
      await app.hook.insertBlocks(mainId, 'BODY', [list, counter]);
      await waitForErrors(app, 0);
      const body = async (): Promise<readonly BlockNode[]> =>
        statementsOf(onlyTopBlock(await currentDocument(app), 'program.main'), 'BODY');

      // (1) A counting loop, after the selected block, with the keyboard cursor in its body.
      await clickBlock(app, counter.id);
      await openQuickInsert(driver);
      await typeInQuickInsert(driver, 'for (int i = 0; i < 10; ++i)');
      await waitForFirstOption(driver, 'Insert “for i”');
      await typeInQuickInsert(driver, Key.ENTER);
      const loop = await waitFor(
        async () => (await body()).find((block) => block.type === 'control.for_range') ?? null,
        { timeout: UI_TIMEOUT_MS, message: 'for i in main' },
      );
      expect((await body()).map((block) => block.id).indexOf(loop.id)).toBe(2);
      expect(loop.fields?.['VAR']).toMatchObject({ name: 'i' });
      expect(loop.fields?.['DIRECTION']).toBe('to');
      expect(loop.inputs).toMatchObject({
        FROM: { expr: [{ num: '0' }] },
        TO: { expr: [{ num: '10' }] },
      });
      await waitFor(
        async () =>
          (await driver.executeScript<string | null>(FOCUSED_CONNECTION_SCRIPT)) === loop.id
            ? true
            : null,
        { timeout: UI_TIMEOUT_MS, message: 'the keyboard cursor on a connection of the loop' },
      );
      await waitFor(async () => (await app.hook.code()).includes('for (int i = 0; i < 10; ++i)'), {
        timeout: UI_TIMEOUT_MS,
        message: async () => `the loop in the C++ (it has:\n${await app.hook.code()})`,
      });

      // (2) A member call, at the keyboard cursor: into the loop's body.
      await waitForDelivery(driver);
      await openQuickInsert(driver);
      await typeInQuickInsert(driver, 'v.push_back(3)');
      await waitForFirstOption(driver, 'Insert “add to v”');
      await typeInQuickInsert(driver, Key.ENTER);
      const added = await waitFor(
        async () => {
          const now = (await body()).find((block) => block.id === loop.id);
          return now === undefined ? null : (statementsOf(now, 'BODY')[0] ?? null);
        },
        { timeout: UI_TIMEOUT_MS, message: 'add 3 to v in the loop' },
      );
      expect(added.type).toBe('coll.add');
      expect(added.fields?.['LIST']).toEqual({ ref: V });
      expect(added.inputs?.['VALUE']).toEqual({ expr: [{ num: '3' }] });
      await waitFor(async () => (await app.hook.code()).includes('v.push_back(3);'), {
        timeout: UI_TIMEOUT_MS,
        message: async () => `v.push_back in the C++ (it has:\n${await app.hook.code()})`,
      });

      // (3) A line that gives no block says why, and the search results stay.
      await waitForDelivery(driver);
      await clickBlock(app, counter.id);
      await openQuickInsert(driver);
      await typeInQuickInsert(driver, 'x = = 1');
      const reason = await waitFor(
        async () =>
          (await driver.findElements(By.css('[data-testid="quick-insert-reason"]')))[0] ?? null,
        { timeout: UI_TIMEOUT_MS, message: 'the reason the line gives no block' },
      );
      expect(await textContent(driver, reason)).toContain(
        "`=` changes a variable, which an expression can't do.",
      );
      expect(await textContent(driver, await reason.findElement(By.css('mark')))).toBe('=');
      const box = await driver.switchTo().activeElement();
      expect(await box.getAttribute('aria-describedby')).toBe(await reason.getAttribute('id'));
      // Another line that gives no block, whose words the search finds: its results stay.
      await typeInQuickInsert(driver, ...Array.from('x = = 1', () => Key.BACK_SPACE), 'while (');
      await waitFor(
        async () => {
          const [why] = await driver.findElements(By.css('[data-testid="quick-insert-reason"]'));
          return why !== undefined &&
            (await textContent(driver, why)).includes('something is missing after')
            ? true
            : null;
        },
        { timeout: UI_TIMEOUT_MS, message: 'the reason for while (' },
      );
      const options = await driver.findElements(
        By.css('[data-testid="quick-insert"] [role="option"]'),
      );
      expect(options.length).toBeGreaterThan(0);
      for (const option of options) {
        expect(await textContent(driver, option)).not.toContain('Insert “');
      }
      await typeInQuickInsert(driver, Key.ESCAPE);
      await waitForTestId(driver, 'quick-insert', false);
      expect((await body()).length).toBe(3);
    },
  );

  it(
    'keep a name that several entities share as a draft, with a fix per candidate (B2C-E0216)',
    { timeout: 300_000 },
    async (context) => {
      const flow = startFlow(context);
      // Textbook style is on, and the program has its own function `max`.
      const example = copyExample('textbook_grades', flow.folders.projects);
      const app = await flow.launch({ dialogs: { open: [example] } });
      const { driver } = app;
      await openFromStartPage(app);
      await foldCodePanel(app);
      await waitForErrors(app, 0);

      // (1) `max` typed into *print*'s text slot: kept as typed, B2C-E0216 in Problems.
      await typeIntoSlot(app, COUNT_PRINT, 'ITEM0', 'VALUE', 'max(1, 2)');
      const call = [{ op: '(' }, { num: '1' }, { op: ',' }, { num: '2' }, { op: ')' }];
      const draft = { expr: [{ text: 'max' }, ...call], draft: true };
      await waitForInput(app, COUNT_PRINT, 'ITEM0', draft, 'the ambiguous name kept as typed');
      await waitForErrors(app, 1);
      await showProblems(driver);
      await waitFor(
        async () =>
          (
            await textContent(
              driver,
              await driver.findElement(By.css('[data-testid="problems-panel"]')),
            )
          ).includes('B2C-E0216')
            ? true
            : null,
        { timeout: UI_TIMEOUT_MS, message: 'B2C-E0216 in Problems' },
      );
      await waitFor(
        async () => ((await underlined(app, COUNT_PRINT, 'ITEM0'))[0] === 'max' ? true : null),
        { timeout: UI_TIMEOUT_MS, message: 'max underlined in the slot' },
      );

      // (2) Fix: Use “std::max” puts the library name in; Ctrl+Z takes it away again.
      await clickFix(driver, 'Fix: Use “std::max”');
      await waitForInput(
        app,
        COUNT_PRINT,
        'ITEM0',
        { expr: [{ kw: 'std::max' }, ...call] },
        'std::max chosen',
      );
      await waitForErrors(app, 0);
      await waitForDelivery(driver);
      await clickBlock(app, COUNT_PRINT);
      await pressCtrl(driver, 'z');
      await waitForInput(app, COUNT_PRINT, 'ITEM0', draft, 'the fix undone');

      // (3) Fix: Use “::max” puts the program's own function in.
      await waitForErrors(app, 1);
      await clickFix(driver, 'Fix: Use “::max”');
      await waitForInput(
        app,
        COUNT_PRINT,
        'ITEM0',
        { expr: [{ ref: 's_max' }, ...call] },
        'the own max chosen',
      );
      await waitForErrors(app, 0);
    },
  );
});
