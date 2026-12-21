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
 *
 * Every key is pressed as a person presses it; what the canvas holds is read from the test hook's
 * document.
 */
import path from 'node:path';

import { By, Key, type WebDriver } from 'selenium-webdriver';
import { describe, expect, it } from 'vitest';

import { type BlockNode, moduleNodes, NodeIds } from '../../support/bdm';
import type { WindowSize } from '../../support/env';
import {
  currentDocument,
  fieldOf,
  foldCodePanel,
  showProblems,
  waitForDelivery,
  waitForErrors,
} from '../../support/editor';
import { clickMiddle, testIdText, textContent } from '../../support/ui';
import { waitFor } from '../../support/wait';
import { clickBlock } from './lib/editor';
import { type FlowApp, startFlow } from './lib/launch';
import { declare, newEmptyProject, openFromStartPage, waitForWrite } from './lib/project';
import { chooseMenuItem, pressCtrl, UI_TIMEOUT_MS, waitForTestId } from './lib/ui';

const SCORE = 'sym_e2e_score';
const BONUS = 'sym_e2e_bonus';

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
});
