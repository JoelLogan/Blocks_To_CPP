/**
 * The block editor in the flow tests, beyond ../../../support/editor.ts: dragging a reporter from
 * the toolbox by its output connection onto a value input, dropping a block on an empty part of
 * the canvas or dragging one there, clicking a block with the pointer, making a variable with the
 * toolbox's *Make a variable*, and reading Blockly's dropdown menu.
 */
import { By, Key, Origin, type WebDriver } from 'selenium-webdriver';

import type { E2ePoint } from '../../../../src/e2e/contract';
import type { App } from '../../../support/app';
import { bringIntoView, visibleCanvas } from '../../../support/canvas';
import { drag, dropPoint } from '../../../support/drag';
import { centerOn, flyoutGrabPoint, type ToolboxEntry } from '../../../support/editor';
import { clickMiddle, middleOf, openCategory, textContent } from '../../../support/ui';
import { sleep, waitFor } from '../../../support/wait';
import { answerDialog, waitForDialog } from './ui';

/** How long Blockly may take to show a block, a connection or a menu. */
const EDITOR_TIMEOUT_MS = 10_000;

/** Waits for a point the hook reports (`null` while it is not on screen). */
function pointOf(locate: () => Promise<E2ePoint | null>, what: string): Promise<E2ePoint> {
  return waitFor(locate, { timeout: EDITOR_TIMEOUT_MS, interval: 200, message: what });
}

/** The ID of a toolbox entry's block in the flyout, once its category is open. */
async function flyoutBlock(app: App, entry: ToolboxEntry): Promise<string> {
  await openCategory(app.driver, entry.category);
  return waitFor(() => app.hook.flyoutBlockId(entry.type, entry.fields ?? {}), {
    timeout: EDITOR_TIMEOUT_MS,
    message: `${entry.type} in the toolbox's ${entry.category} category`,
  });
}

/**
 * Drags a reporter or predicate from the toolbox so that its output connection lands on value
 * input `input` of block `targetId`, where Blockly connects it if the type rule allows (the
 * target is centred first, then the category is opened and the flyout block looked up).
 */
export async function dragValueFromToolbox(
  app: App,
  entry: ToolboxEntry,
  targetId: string,
  input: string,
): Promise<void> {
  await centerOn(app, targetId);
  await bringIntoView(app.driver, () =>
    pointOf(() => app.hook.connectionPoint(targetId, input), `input ${input} of ${targetId}`),
  );
  const blockId = await flyoutBlock(app, entry);
  const grab = await flyoutGrabPoint(app, blockId);
  const own = await pointOf(
    () => app.hook.connectionPoint(blockId, 'output'),
    `the output connection of ${entry.type}`,
  );
  const target = await pointOf(
    () => app.hook.connectionPoint(targetId, input),
    `input ${input} of ${targetId}`,
  );
  await drag(app.driver, grab, dropPoint(grab, own, target));
  // Blockly finishes the drop (connecting, or bumping a refused block away) in the next frames.
  await sleep(400);
}

/**
 * Runs in the webview: a point of the visible canvas (`arguments[0..3]`: left, top, right,
 * bottom) at the corner of a `arguments[4]` × `arguments[5]` box of empty canvas background,
 * searched from the bottom left (away from the trash can and the zoom buttons on the right);
 * `null` when there is none. Only the pointer must be over the background: a dropped block may
 * overlap others, and a definition has no connection that could snap to them.
 */
const EMPTY_AREA = `
  const [left, top, right, bottom, width, height] = arguments;
  const empty = (x, y) => {
    const element = document.elementFromPoint(x, y);
    return element !== null && element.classList.contains('blocklyMainBackground');
  };
  for (let y = bottom - height; y >= top; y -= 16) {
    for (let x = left; x + width <= right; x += 16) {
      let free = true;
      for (let dy = 0; dy <= height && free; dy += 16) {
        for (let dx = 0; dx <= width && free; dx += 16) {
          free = empty(x + dx, y + dy);
        }
      }
      if (free) {
        return [x + 24, y + 24];
      }
    }
  }
  return null;
`;

/** How often {@link dropOnCanvas} scrolls the canvas to find an empty area before it gives up. */
const EMPTY_AREA_SCROLLS = 10;

/**
 * A point of an empty `width` × `height` area of the visible canvas (see {@link EMPTY_AREA}),
 * 24 pixels inside its top left corner, or `null`.
 */
async function emptyArea(app: App, width = 160, height = 80): Promise<[number, number] | null> {
  const rect = await visibleCanvas(app.driver);
  const found: unknown = await app.driver.executeScript(
    EMPTY_AREA,
    rect.left + 8,
    rect.top + 8,
    rect.right - 8,
    rect.bottom - 8,
    width,
    height,
  );
  return Array.isArray(found) && found.length === 2 && found.every((n) => typeof n === 'number')
    ? (found as [number, number])
    : null;
}

/**
 * Drags a block from the toolbox to an empty part of the visible canvas (not onto a block). In a
 * small window (800 × 560) the blocks may cover the whole visible canvas; the canvas is then
 * scrolled up a view at a time (as dragging its background does; Blockly lets it go on until
 * about half a view of empty canvas shows below the blocks) until an empty area shows.
 */
export async function dropOnCanvas(app: App, entry: ToolboxEntry): Promise<void> {
  const blockId = await flyoutBlock(app, entry);
  let found = await emptyArea(app);
  for (let scroll = 0; found === null && scroll < EMPTY_AREA_SCROLLS; scroll++) {
    const rect = await visibleCanvas(app.driver);
    await app.hook.scrollCanvasBy(0, -Math.max(40, Math.round(rect.bottom - rect.top - 40)));
    await sleep(100);
    found = await emptyArea(app);
  }
  if (found === null) {
    throw new Error('The visible canvas has no empty area to drop a block on');
  }
  const grab = await flyoutGrabPoint(app, blockId);
  const [x, y] = found;
  await drag(app.driver, grab, { x, y });
  await sleep(400);
}

/**
 * Drags block `blockId` (with the blocks below it, as Blockly takes them) out of where it is to
 * an empty part of the visible canvas, well away from every other block: the middle of an empty
 * area one and a half times the size {@link dropOnCanvas} looks for, so no connection is near
 * enough to snap to. Where the blocks fill the visible canvas (800 × 560), it is scrolled so they move
 * up, a little at a time, until such an area shows below them. A statement left there with its
 * stack is parked (ADR-0012).
 */
export async function dragToEmptyArea(app: App, blockId: string): Promise<void> {
  await centerOn(app, blockId);
  let found = await emptyArea(app, 240, 120);
  for (let scroll = 0; found === null && scroll < EMPTY_AREA_SCROLLS; scroll++) {
    // The blocks move up by a fifth of a view, the block itself still on screen.
    const rect = await visibleCanvas(app.driver);
    await app.hook.scrollCanvasBy(0, -Math.max(20, Math.round((rect.bottom - rect.top) / 5)));
    await sleep(100);
    found = await emptyArea(app, 240, 120);
  }
  if (found === null) {
    throw new Error('The visible canvas has no empty area to drag a block to');
  }
  const grab = await pointOf(() => app.hook.grabPoint(blockId), `block ${blockId} on screen`);
  const [x, y] = found;
  await drag(app.driver, grab, { x: x - 24 + 120, y: y - 24 + 60 });
  await sleep(400);
}

/** The toolbox flyout's buttons (Blockly's `FlyoutButton`). */
const FLYOUT_BUTTONS = '.blocklyToolboxFlyout .blocklyFlyoutButton';

/** The text of the Variables category's button (src/editor/toolbox/contents.ts). */
const MAKE_VARIABLE = 'Make a variable';

/**
 * Makes a variable as a person does (docs/spec/04-user-interface.md §4.2): clicks *Make a
 * variable* in the Variables category, types `name` over the suggested one in the first dialog
 * (Enter goes on), and clicks the button of `type` (`int`, `double`, `bool`, `char`, `string`) in
 * the second. The declaration goes where *Make a variable* puts it: before the selected
 * statement, or at the top of the selected function or of `main`.
 */
export async function makeVariable(app: App, name: string, type: string): Promise<void> {
  await openCategory(app.driver, 'Variables');
  const button = await waitFor(
    async () => {
      for (const candidate of await app.driver.findElements(By.css(FLYOUT_BUTTONS))) {
        if ((await textContent(app.driver, candidate)) === MAKE_VARIABLE) {
          return candidate;
        }
      }
      return null;
    },
    { timeout: EDITOR_TIMEOUT_MS, message: `the button "${MAKE_VARIABLE}" in the toolbox` },
  );
  await clickMiddle(app.driver, button);
  await waitForDialog(app.driver, /Name of the new variable/);
  // The name field has the focus, with the suggested name in it.
  await app.driver
    .actions({ async: true })
    .keyDown(Key.CONTROL)
    .sendKeys('a')
    .keyUp(Key.CONTROL)
    .sendKeys(name, Key.ENTER)
    .perform();
  await waitForDialog(app.driver, /What kind of value/);
  await answerDialog(app.driver, type);
}

/** Clicks a block with the pointer at its grab point (which selects it and gives it the focus). */
export async function clickBlock(app: App, blockId: string): Promise<void> {
  await centerOn(app, blockId);
  const point = await pointOf(() => app.hook.grabPoint(blockId), `block ${blockId} on screen`);
  await app.driver
    .actions({ async: true })
    .move({ x: Math.round(point.x), y: Math.round(point.y), origin: Origin.VIEWPORT })
    .click()
    .perform();
  await waitForSelected(app, blockId);
}

/** Whether a block is Blockly's selected block (its SVG group has `blocklySelected`). */
export async function isSelected(app: App, blockId: string): Promise<boolean> {
  const element = await app.hook.blockElement(blockId);
  if (element === null) {
    return false;
  }
  const classes: string | null = await element.getAttribute('class');
  return (classes ?? '').split(/\s+/).includes('blocklySelected');
}

/** Waits until block `blockId` is selected. */
export async function waitForSelected(app: App, blockId: string): Promise<void> {
  await waitFor(() => isSelected(app, blockId), {
    timeout: EDITOR_TIMEOUT_MS,
    message: `block ${blockId} to be selected`,
  });
}

/** The labels of the open dropdown menu's items, once it is shown. */
export async function menuLabels(driver: WebDriver): Promise<string[]> {
  return waitFor(
    async () => {
      // Every item of the open menu, also those scrolled out of its view: a menu near the
      // window's edge is shortened and scrolled to the current choice.
      const menus = await driver.findElements(By.css('.blocklyDropDownDiv'));
      const open = [];
      for (const menu of menus) {
        if (await menu.isDisplayed()) {
          open.push(menu);
        }
      }
      if (open.length !== 1 || open[0] === undefined) {
        return null;
      }
      const items = await open[0].findElements(By.css('.blocklyMenuItem'));
      const labels: string[] = [];
      for (const item of items) {
        labels.push(await textContent(driver, item));
      }
      return labels.length > 0 ? labels : null;
    },
    { timeout: EDITOR_TIMEOUT_MS, message: 'the dropdown menu' },
  );
}

/** Closes Blockly's open dropdown menu with Escape. */
export async function closeMenu(driver: WebDriver): Promise<void> {
  await driver.actions({ async: true }).sendKeys(Key.ESCAPE).perform();
  await waitFor(
    async () => {
      for (const item of await driver.findElements(
        By.css('.blocklyDropDownDiv .blocklyMenuItem'),
      )) {
        if (await item.isDisplayed()) {
          return false;
        }
      }
      return true;
    },
    { timeout: EDITOR_TIMEOUT_MS, message: 'the dropdown menu to close' },
  );
}

/**
 * Clicks the type labelled `label` in the open type picker (a type field's popover,
 * docs/plans/m3-contracts/w4-editor-tools.md §2.2), once it lists it; an option below the list's
 * visible part (a module's types come after the 16 built-in ones) is scrolled into it first, as
 * a person scrolls the list.
 */
export async function choosePickerType(driver: WebDriver, label: string): Promise<void> {
  const option = await waitFor(
    async () => {
      for (const item of await driver.findElements(By.css('.b2c-type-picker [role="option"]'))) {
        if ((await item.isDisplayed()) && (await textContent(driver, item)) === label) {
          return item;
        }
      }
      return null;
    },
    { timeout: EDITOR_TIMEOUT_MS, message: `the type picker's option ${label}` },
  );
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'nearest' });", option);
  // Blockly's dropdown slides into place as it opens (DropDownDiv.ANIMATION_TIME, 0.25 s): a
  // click aimed at the option's middle while it moves can land on a heading of the picker, which
  // keeps it open. So the option is clicked once it is where it was a beat ago.
  let last = '';
  await waitFor(
    async () => {
      const { x, y } = await middleOf(driver, option);
      const here = `${String(x)},${String(y)}`;
      const still = here === last;
      last = here;
      if (!still) {
        await sleep(50);
      }
      return still;
    },
    { timeout: EDITOR_TIMEOUT_MS, message: `the type picker's option ${label} to stop moving` },
  );
  await clickMiddle(driver, option);
}
