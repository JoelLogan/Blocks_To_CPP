/** Category colours, icons and the themes (src/theme/). */
import * as Blockly from 'blockly/core';
import { describe, expect, it } from 'vitest';

import {
  BLOCK_DEFS,
  CANVAS_COLOUR,
  CATEGORY_IDS,
  CATEGORY_STYLE,
  EXPRESSION_BLOCK_STYLE,
  NEUTRAL_COLOUR,
  PLACEHOLDER_BLOCK_STYLE,
  SLOT_PALETTE,
  SLOT_TOKEN_KINDS,
  TOOLBOX,
  b2cDarkTheme,
  b2cLightTheme,
  b2cTheme,
  blockStyleFor,
  contrastRatio,
  isHexColour,
  mix,
  toolboxCategoryStyle,
  type ThemeMode,
} from '../src';

const MODES: readonly ThemeMode[] = ['light', 'dark'];

/** A `#rrggbb` colour in OKLab (Björn Ottosson's matrices, from linear sRGB). */
function oklab(hex: string): [number, number, number] {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const c = Number.parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

/** The OKLab distance of two colours, times 100 (about 2 is just noticeable side by side). */
function oklabDistance(a: string, b: string): number {
  const [x, y] = [oklab(a), oklab(b)];
  return 100 * Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]);
}

/** Every colour a block can have, per theme. */
function blockColours(mode: ThemeMode): [string, string][] {
  return [
    ...CATEGORY_IDS.map((id): [string, string] => [id, CATEGORY_STYLE[id].colour[mode]]),
    ['expression', NEUTRAL_COLOUR.expression[mode]],
    ['placeholder', NEUTRAL_COLOUR.placeholder[mode]],
  ];
}

describe('category styles', () => {
  it('cover every toolbox category, in toolbox order, with the toolbox icons', () => {
    expect(CATEGORY_IDS).toEqual(TOOLBOX.map((category) => category.id));
    for (const category of TOOLBOX) {
      expect(CATEGORY_STYLE[category.id].icon).toBe(category.icon);
    }
    expect(CATEGORY_IDS.map((id) => CATEGORY_STYLE[id].icon)).toEqual([
      '▶',
      'x',
      '∑',
      '◇',
      '“ ”',
      '⋔',
      '↻',
      '⌨',
      'ƒ',
      '☰',
      '◆',
      '▤',
      '⚠',
    ]);
  });

  it.each(MODES)('give white block text at least 4.5:1 contrast in the %s theme', (mode) => {
    for (const [name, colour] of blockColours(mode)) {
      expect(isHexColour(colour), name).toBe(true);
      expect(contrastRatio(colour, '#ffffff'), `${name} ${colour}`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it.each(MODES)('stand out from the %s canvas by at least 3:1', (mode) => {
    for (const [name, colour] of blockColours(mode)) {
      expect(
        contrastRatio(colour, CANVAS_COLOUR[mode]),
        `${name} ${colour}`,
      ).toBeGreaterThanOrEqual(3);
    }
  });

  it.each(MODES)('are thirteen different colours in the %s theme', (mode) => {
    expect(new Set(CATEGORY_IDS.map((id) => CATEGORY_STYLE[id].colour[mode])).size).toBe(13);
  });

  it.each(MODES)('keep every two categories at least 6 apart in OKLab in the %s theme', (mode) => {
    // M2's own closest pair, Logic and Control, is 6.3 apart in the light theme.
    for (const [index, a] of CATEGORY_IDS.entries()) {
      for (const b of CATEGORY_IDS.slice(index + 1)) {
        const distance = oklabDistance(
          CATEGORY_STYLE[a].colour[mode],
          CATEGORY_STYLE[b].colour[mode],
        );
        expect(distance, `${a} and ${b}`).toBeGreaterThanOrEqual(6);
      }
    }
  });

  it('keep the colours of milestone M2', () => {
    expect(CATEGORY_STYLE.program.colour).toEqual({ light: '#7a6001', dark: '#8b6e01' });
    expect(CATEGORY_STYLE.functions.colour).toEqual({ light: '#b80049', dark: '#ca2356' });
  });
});

describe('themes', () => {
  it('keep the M0 names and workspace colours', () => {
    expect(b2cLightTheme.name).toBe('b2c-light');
    expect(b2cDarkTheme.name).toBe('b2c-dark');
    expect(b2cLightTheme.getComponentStyle('workspaceBackgroundColour')).toBe('#f7f8fb');
    expect(b2cDarkTheme.getComponentStyle('workspaceBackgroundColour')).toBe('#191d26');
    expect(b2cTheme('light')).toBe(b2cLightTheme);
    expect(b2cTheme('dark')).toBe(b2cDarkTheme);
  });

  it('draw the toolbox flyout opaque, so the canvas does not show through it', () => {
    expect(b2cLightTheme.getComponentStyle('flyoutOpacity')).toBe('1');
    expect(b2cDarkTheme.getComponentStyle('flyoutOpacity')).toBe('1');
  });

  it.each([
    ['light', b2cLightTheme],
    ['dark', b2cDarkTheme],
  ] as const)(
    'define a block style for every catalog block and the internal blocks (%s)',
    (mode, theme) => {
      for (const def of BLOCK_DEFS) {
        const style = theme.blockStyles[blockStyleFor(def.category, def.shape)];
        expect(style, def.id).toBeDefined();
        expect(style?.colourPrimary).toBe(CATEGORY_STYLE[def.category].colour[mode]);
        expect(style?.hat).toBe(def.shape === 'hat' || def.shape === 'definition' ? 'cap' : '');
      }
      expect(theme.blockStyles[EXPRESSION_BLOCK_STYLE]?.colourPrimary).toBe(
        NEUTRAL_COLOUR.expression[mode],
      );
      expect(theme.blockStyles[PLACEHOLDER_BLOCK_STYLE]?.colourPrimary).toBe(
        NEUTRAL_COLOUR.placeholder[mode],
      );
      for (const id of CATEGORY_IDS) {
        expect(theme.categoryStyles[toolboxCategoryStyle(id)]?.colour).toBe(
          CATEGORY_STYLE[id].colour[mode],
        );
      }
    },
  );

  it('use darker secondary and tertiary colours, so shadow text keeps its contrast', () => {
    const ours = Object.entries(b2cLightTheme.blockStyles).filter(([name]) =>
      name.startsWith('b2c_'),
    );
    expect(ours.length).toBe(2 * CATEGORY_IDS.length + 2);
    for (const [, style] of ours) {
      expect(contrastRatio(style.colourSecondary, '#ffffff')).toBeGreaterThanOrEqual(
        contrastRatio(style.colourPrimary, '#ffffff'),
      );
      expect(contrastRatio(style.colourTertiary, '#ffffff')).toBeGreaterThanOrEqual(
        contrastRatio(style.colourSecondary, '#ffffff'),
      );
    }
  });

  it('are registered with Blockly under their names', () => {
    expect(Blockly.registry.getObject(Blockly.registry.Type.THEME, 'b2c-light')).toBe(
      b2cLightTheme,
    );
    expect(Blockly.registry.getObject(Blockly.registry.Type.THEME, 'b2c-dark')).toBe(b2cDarkTheme);
  });
});

describe('expression slot colours', () => {
  it.each(MODES)(
    'reach 4.5:1 on the slot in the %s theme, for every token kind and the error line',
    (mode) => {
      const palette = SLOT_PALETTE[mode];
      expect(isHexColour(palette.background)).toBe(true);
      for (const kind of SLOT_TOKEN_KINDS) {
        const colour = palette.tokens[kind];
        expect(isHexColour(colour), kind).toBe(true);
        expect(contrastRatio(colour, palette.background), kind).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrastRatio(palette.error, palette.background)).toBeGreaterThanOrEqual(4.5);
    },
  );

  it('tell the main kinds apart by colour too (colour is never the only cue)', () => {
    const { tokens } = SLOT_PALETTE.light;
    const main = [tokens.num, tokens.str, tokens.var, tokens.fn, tokens.op, tokens.kw, tokens.text];
    expect(new Set(main).size).toBe(main.length);
  });
});

describe('colour helpers', () => {
  it('mix and measure colours', () => {
    expect(mix('#000000', '#ffffff', 0.5)).toBe('#808080');
    expect(mix('#123456', '#000000', 0)).toBe('#123456');
    expect(contrastRatio('#000000', '#ffffff')).toBeCloseTo(21, 5);
    expect(contrastRatio('#777777', '#777777')).toBe(1);
    expect(() => mix('red', '#000000', 0.5)).toThrow(RangeError);
  });
});
