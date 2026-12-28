import { BLOCK_DEFS, catalogBlock, STANDARD_NAMESPACES, TOOLBOX } from '@blocks2cpp/blockly-ext';
import type { ToolchainCapabilities } from '@blocks2cpp/ipc-types';
import { beforeEach, describe, expect, it } from 'vitest';

import { resetAppStore, useAppStore } from '../../app/store';
import {
  documentFixture,
  projectFixture,
  settingsFixture,
  toolchainFixture,
} from '../../app/testing/fixtures';
import {
  AWAITED,
  BASIC_BLOCKS,
  BASIC_FIELDS,
  BASIC_OPTIONS,
  BASIC_TYPES,
  blockGate,
  CATALOG_ROW_KEYS,
  blockLabelParts,
  categoryGate,
  CPP_OPTION_LABELS,
  type EditorMode,
  hasFullCppLabel,
  editorMode,
  gate,
  gateText,
  labelParts,
  labelTemplate,
  modeKey,
  optionGate,
  optionLabel,
  partsMissingFromCppLabel,
  REQUIREMENTS,
  requirementKey,
  standardAtLeast,
  typeGate,
} from '.';

const CAPABLE: ToolchainCapabilities = {
  standards: ['c++17', 'c++20', 'c++23'],
  stdFormat: true,
  sanitizers: true,
  sarif: true,
};

function mode(overrides: Partial<EditorMode> = {}): EditorMode {
  return {
    labels: 'friendly',
    showAdvanced: false,
    standard: 'c++20',
    toolchain: CAPABLE,
    ...overrides,
  };
}

describe('gate', () => {
  it('allows what has no requirement', () => {
    expect(gate(undefined, mode())).toEqual({ allowed: true });
    expect(gate({}, mode())).toEqual({ allowed: true });
  });

  it('hides advanced things until Show advanced blocks is on', () => {
    expect(gate({ advanced: true }, mode())).toEqual({ allowed: false, reason: 'advanced' });
    expect(gate({ advanced: true }, mode({ showAdvanced: true }))).toEqual({ allowed: true });
    // Advanced comes first, even with a fallback.
    expect(gate({ advanced: true, fallback: true }, mode())).toMatchObject({ reason: 'advanced' });
  });

  it('needs the standard, or a fallback', () => {
    const needs23 = { standard: 'c++23' } as const;
    expect(gate(needs23, mode())).toEqual({ allowed: false, reason: 'standard', needs: 'c++23' });
    expect(gate(needs23, mode({ standard: 'c++23' }))).toEqual({ allowed: true });
    expect(gate(needs23, mode({ standard: 'c++26' }))).toEqual({ allowed: true });
    expect(gate({ ...needs23, fallback: true }, mode({ standard: 'c++17' }))).toEqual({
      allowed: true,
    });
  });

  it('needs the capability when the toolchain is known, or a fallback', () => {
    const format = { standard: 'c++20', capability: 'stdFormat' } as const;
    const old = mode({ toolchain: { ...CAPABLE, stdFormat: false } });
    expect(gate(format, old)).toEqual({ allowed: false, reason: 'toolchain', needs: 'stdFormat' });
    expect(gate(format, mode())).toEqual({ allowed: true });
    // Not known yet: the build reports it, the toolbox hides nothing.
    expect(gate(format, mode({ toolchain: null }))).toEqual({ allowed: true });
    expect(gate({ ...format, fallback: true }, old)).toEqual({ allowed: true });
    // The standard is checked first.
    expect(gate(format, { ...old, standard: 'c++17' })).toMatchObject({ reason: 'standard' });
  });

  it('orders the standards', () => {
    expect(standardAtLeast('c++20', 'c++17')).toBe(true);
    expect(standardAtLeast('c++20', 'c++20')).toBe(true);
    expect(standardAtLeast('c++17', 'c++20')).toBe(false);
    expect(standardAtLeast('c++26', 'c++23')).toBe(true);
  });

  it('says why something is not offered', () => {
    expect(gateText({ allowed: true })).toBeNull();
    expect(gateText({ allowed: false, reason: 'advanced' })).toBe(
      'An advanced block: turn on “Show advanced blocks” in Settings to use it.',
    );
    expect(gateText({ allowed: false, reason: 'standard', needs: 'c++23' })).toBe(
      "Needs C++23 or newer (the project's C++ standard).",
    );
    expect(gateText({ allowed: false, reason: 'toolchain', needs: 'stdFormat' })).toBe(
      'Needs a compiler with std::format (GCC 13 or newer).',
    );
  });
});

describe('the requirements table', () => {
  it('gates the rows the plans name', () => {
    expect(optionGate('var.change', 'OP', 'xor', mode())).toMatchObject({ reason: 'advanced' });
    expect(optionGate('var.change', 'OP', 'xor', mode({ showAdvanced: true })).allowed).toBe(true);
    expect(optionGate('var.change', 'OP', 'add', mode()).allowed).toBe(true);
    expect(optionGate('text.find', 'OP', 'starts', mode({ standard: 'c++17' })).allowed).toBe(true);
    expect(categoryGate('memory', mode())).toMatchObject({ reason: 'advanced' });
    expect(categoryGate('variables', mode()).allowed).toBe(true);
    expect(blockGate('var.declare', mode()).allowed).toBe(true);
    expect(typeGate('int', mode()).allowed).toBe(true);
  });

  it('offers format … with everywhere: C++17 has its helper (03 §3.7.4, w4-editor-tools.md §7)', () => {
    expect(AWAITED.has('block:text.format')).toBe(false);
    expect(REQUIREMENTS.get('block:text.format')).toEqual({
      standard: 'c++20',
      capability: 'stdFormat',
      fallback: true,
    });
    expect(blockGate('text.format', mode()).allowed).toBe(true);
    expect(blockGate('text.format', mode({ standard: 'c++17' })).allowed).toBe(true);
    const old = { ...CAPABLE, stdFormat: false };
    expect(blockGate('text.format', mode({ toolchain: old })).allowed).toBe(true);
    expect(blockGate('text.format', mode({ toolchain: null })).allowed).toBe(true);
    expect(BASIC_BLOCKS.has('text.format')).toBe(false);
  });

  it("refuses an option of a block that is itself refused, for the block's reason", () => {
    const basic = mode();
    expect(optionGate('program.check', 'ANY', 'x', basic)).toEqual(
      blockGate('program.check', basic),
    );
    expect(optionGate('program.check', 'ANY', 'x', basic)).toMatchObject({ reason: 'advanced' });
  });

  /** Whether the block, option or category a row names is in the catalog (`null` for a type). */
  function targetExists(key: string): boolean | null {
    const block = /^block:(.+)$/.exec(key);
    const option = /^option:([^.]+\.[^.]+)\.([A-Z][A-Z0-9_]*)=(.+)$/.exec(key);
    const category = /^category:(.+)$/.exec(key);
    if (block?.[1] !== undefined) {
      return catalogBlock(block[1]) !== undefined;
    }
    if (option?.[1] !== undefined) {
      const field = catalogBlock(option[1])?.fields.find((f) => f.name === option[2]);
      // A checkbox's values are `true` and `false`; a namespace field's standard ones are those
      // of its closed list, which the catalog does not list.
      const values =
        field?.kind === 'checkbox'
          ? ['true', 'false']
          : field?.kind === 'namespace'
            ? STANDARD_NAMESPACES.map(([, v]) => v)
            : field?.options.map(([, v]) => v);
      return values?.includes(option[3] ?? '') === true;
    }
    if (category?.[1] !== undefined) {
      return TOOLBOX.some((candidate) => candidate.id === category[1]);
    }
    expect(key.startsWith('type:'), key).toBe(true);
    return null;
  }

  it('names a block, option or category of the catalog in every row, or says what brings it', () => {
    for (const key of REQUIREMENTS.keys()) {
      if (!AWAITED.has(key)) {
        expect(targetExists(key), `${key} names nothing in the catalog`).not.toBe(false);
      }
    }
  });

  it('awaits only what has not landed: a row whose target exists leaves AWAITED', () => {
    for (const [key, work] of AWAITED) {
      expect(REQUIREMENTS.has(key), key).toBe(true);
      expect(
        targetExists(key),
        `${key} is in the catalog now (${work}): take it out of AWAITED`,
      ).toBe(false);
    }
  });

  it("gates every operator of change beyond M2's and append", () => {
    const ungated = new Set(['add', 'sub', 'mul', 'div', 'mod', 'append']);
    const field = catalogBlock('var.change')?.fields.find((f) => f.name === 'OP');
    expect(field).toBeDefined();
    for (const [, value] of field?.options ?? []) {
      if (!ungated.has(value)) {
        expect(REQUIREMENTS.has(requirementKey('option', 'var.change', 'OP', value)), value).toBe(
          true,
        );
      }
    }
  });

  it('decides every catalog block: a row or basic, never both (w4-editor-tools.md §2.1)', () => {
    for (const def of BLOCK_DEFS) {
      const row = REQUIREMENTS.has(requirementKey('block', def.id));
      expect(row || BASIC_BLOCKS.has(def.id), `${def.id} has no gating decision`).toBe(true);
      expect(row && BASIC_BLOCKS.has(def.id), `${def.id} is both basic and gated`).toBe(false);
    }
    for (const id of BASIC_BLOCKS) {
      expect(catalogBlock(id), `${id} is not in the catalog`).toBeDefined();
    }
  });

  it('decides every dropdown option of the catalog', () => {
    const listed = new Set<string>();
    for (const def of BLOCK_DEFS) {
      for (const field of def.fields.filter((f) => f.kind === 'dropdown')) {
        const basic = BASIC_OPTIONS[`${def.id}.${field.name}`] ?? [];
        for (const [, value] of field.options) {
          listed.add(`${def.id}.${field.name}=${value}`);
          const row = REQUIREMENTS.has(requirementKey('option', def.id, field.name, value));
          expect(row || basic.includes(value), `${def.id}.${field.name}=${value}`).toBe(true);
          expect(row && basic.includes(value), `${def.id}.${field.name}=${value}`).toBe(false);
        }
      }
    }
    for (const [key, values] of Object.entries(BASIC_OPTIONS)) {
      for (const value of values) {
        expect(listed.has(`${key}=${value}`), `${key}=${value} is not in the catalog`).toBe(true);
      }
    }
  });

  it('decides every checkbox of the catalog, the shared ticks included', () => {
    const listed = new Set<string>();
    for (const def of BLOCK_DEFS) {
      for (const field of def.fields.filter((f) => f.kind === 'checkbox')) {
        const key = `${def.id}.${field.name}`;
        listed.add(key);
        // Basic, or gated in the catalog (unchecked access, `static`, w4-editor-tools.md §7).
        const gated = field.advanced !== undefined || field.requires !== undefined;
        expect(BASIC_FIELDS.has(key) || gated, `${key} has no gating decision`).toBe(true);
        expect(BASIC_FIELDS.has(key) && gated, `${key} is both basic and gated`).toBe(false);
      }
    }
    expect(listed).toContain('func.define.SHARED');
    for (const key of BASIC_FIELDS) {
      expect(listed.has(key), `${key} is not a checkbox of the catalog`).toBe(true);
    }
  });

  it('decides every type a type field or row of the catalog lists', () => {
    for (const def of BLOCK_DEFS) {
      const types = [
        ...def.fields.flatMap((field) => field.types),
        ...def.extra.flatMap((extra) => extra.types),
      ];
      for (const type of types) {
        const row = REQUIREMENTS.has(requirementKey('type', type));
        expect(row || BASIC_TYPES.has(type), `${def.id}: ${type}`).toBe(true);
      }
    }
  });

  it('hides the blocks W4E-1 makes advanced, and never hides a form with a fallback', () => {
    for (const id of [
      'program.use_header',
      'program.use_module',
      'program.check',
      'control.fallthrough',
    ]) {
      expect(blockGate(id, mode()), id).toMatchObject({ reason: 'advanced' });
      expect(blockGate(id, mode({ showAdvanced: true })).allowed, id).toBe(true);
    }
    const old = mode({ standard: 'c++17' });
    expect(blockGate('coll.contains', old).allowed).toBe(true);
    expect(optionGate('text.find', 'OP', 'starts', old).allowed).toBe(true);
  });

  it("reads the blocks' and options' rows from the catalog's advanced and requires keys", () => {
    expect([...CATALOG_ROW_KEYS].sort()).toEqual(
      [
        'block:coll.contains',
        'block:control.fallthrough',
        'block:program.check',
        'block:program.use_header',
        'block:program.use_module',
        'block:text.format',
        'option:coll.item.CHECKED=false',
        'option:coll.set_item.CHECKED=false',
        'option:text.find.OP=ends',
        'option:text.find.OP=starts',
        'option:var.declare.STATIC=true',
        ...['and', 'or', 'xor', 'shl', 'shr'].map((value) => `option:var.change.OP=${value}`),
      ].sort(),
    );
    expect(REQUIREMENTS.get('block:program.check')).toEqual({ advanced: true });
    expect(REQUIREMENTS.get('option:text.find.OP=starts')).toEqual({
      standard: 'c++20',
      fallback: true,
    });
    // An option's keys are on the option; a checkbox's gate its value other than its default.
    expect(REQUIREMENTS.get('option:var.change.OP=xor')).toEqual({ advanced: true });
    expect(REQUIREMENTS.get('option:var.declare.STATIC=true')).toEqual({ advanced: true });
    expect(REQUIREMENTS.get('option:coll.item.CHECKED=false')).toEqual({ advanced: true });
    // By hand: only categories, types, the standard namespaces of a namespace field and the rows
    // still waiting for their block.
    for (const key of REQUIREMENTS.keys()) {
      if (!CATALOG_ROW_KEYS.has(key)) {
        const hand =
          key.startsWith('category:') ||
          key.startsWith('type:') ||
          /^option:program\.use_namespace(_here)?\.NS=::std/.test(key) ||
          AWAITED.has(key);
        expect(hand, `${key} belongs in the catalog`).toBe(true);
      }
    }
  });

  it("offers in both use namespace menus the standard sub-namespaces of the project's standard", () => {
    // w3-modules.md §1.4, 03 §3.7.13: std::numbers, std::ranges and std::views from C++20, the
    // others always; a block that holds one keeps it, and the analyser reports B2C-E0703.
    const old = mode({ standard: 'c++17' });
    for (const block of ['program.use_namespace', 'program.use_namespace_here']) {
      expect(blockGate(block, mode()).allowed, block).toBe(true);
      for (const [, value] of STANDARD_NAMESPACES) {
        const newer = ['::std::numbers', '::std::ranges', '::std::views'].includes(value);
        expect(optionGate(block, 'NS', value, old), `${block} ${value}`).toEqual(
          newer ? { allowed: false, reason: 'standard', needs: 'c++20' } : { allowed: true },
        );
        expect(optionGate(block, 'NS', value, mode()).allowed, `${block} ${value}`).toBe(true);
      }
      // A user namespace's symbol ID has no row.
      expect(optionGate(block, 'NS', 'sym_geo', old).allowed).toBe(true);
    }
    expect(BASIC_BLOCKS.has('program.use_namespace_here')).toBe(true);
  });

  it('builds its keys', () => {
    expect(requirementKey('block', 'text.format')).toBe('block:text.format');
    expect(requirementKey('option', 'var.change', 'OP', 'xor')).toBe('option:var.change.OP=xor');
    expect(requirementKey('category', 'memory')).toBe('category:memory');
    expect(requirementKey('type', '{"array":["int",3]}')).toBe('type:{"array":["int",3]}');
  });
});

function requireBlock(id: string): NonNullable<ReturnType<typeof catalogBlock>> {
  const def = catalogBlock(id);
  if (def === undefined) {
    throw new Error(`no block ${id}`);
  }
  return def;
}

describe('labels', () => {
  it('splits every Friendly label as the catalog generator does', () => {
    for (const def of BLOCK_DEFS) {
      expect(labelParts(def.label.friendly), def.id).toEqual(def.labelParts);
      expect(blockLabelParts(def, 'friendly'), def.id).toBe(def.labelParts);
    }
  });

  it('names only parts of the block in every C++ label', () => {
    for (const def of BLOCK_DEFS) {
      const names = new Set(
        [...def.fields, ...def.inputs, ...def.statements].map((part) => part.name),
      );
      for (const part of labelParts(def.label.cpp)) {
        if ('arg' in part) {
          expect(names.has(part.arg), `${def.id}: %${part.arg}`).toBe(true);
        }
      }
    }
  });

  it('keeps punctuation with its text and finds repeat markers only as words', () => {
    expect(labelParts('%LIST.push_back(%VALUE);')).toEqual([
      { arg: 'LIST' },
      { text: '.push_back(' },
      { arg: 'VALUE' },
      { text: ');' },
    ]);
    expect(labelParts('%ITEM && …')).toEqual([{ arg: 'ITEM' }, { text: '&&' }, { repeat: true }]);
    expect(labelParts('{%ITEM, …}')).toEqual([{ text: '{' }, { arg: 'ITEM' }, { text: ', …}' }]);
    expect(labelParts('100% %x  of\t%A')).toEqual([{ text: '100% %x of' }, { arg: 'A' }]);
  });

  it('chooses the template by mode', () => {
    const def = catalogBlock('coll.add');
    expect(def).toBeDefined();
    if (def === undefined) {
      return;
    }
    expect(labelTemplate(def, 'friendly')).toBe(def.label.friendly);
    expect(labelTemplate(def, 'cpp')).toBe(def.label.cpp);
    expect(hasFullCppLabel(def)).toBe(true);
    expect(blockLabelParts(def, 'cpp')).toEqual(labelParts(def.label.cpp, { cpp: true }));
  });

  it("reads a C++ template's { … } as a statement body, never as a repeated group", () => {
    expect(blockLabelParts(requireBlock('control.forever'), 'cpp')).toEqual([
      { text: 'while (true) { … }' },
    ]);
    expect(blockLabelParts(requireBlock('control.repeat'), 'cpp')).toEqual([
      { text: 'for (int i = 0; i <' },
      { arg: 'TIMES' },
      { text: '; ++i) { … }' },
    ]);
    // A repeated group outside braces stays one.
    expect(labelParts('try { %TRY } catch { %CATCH } …', { cpp: true }).at(-1)).toEqual({
      repeat: true,
    });
    // The Friendly reading is unchanged.
    expect(labelParts('while (true) { … }')).toContainEqual({ repeat: true });
  });

  it('lays out a C++ label with a repeat part only for a block that has a repeated part', () => {
    for (const def of BLOCK_DEFS) {
      if (!hasFullCppLabel(def)) {
        continue;
      }
      const repeated = [...def.fields, ...def.inputs, ...def.statements].some(
        (part) => 'repeat' in part && part.repeat !== null,
      );
      const parts = blockLabelParts(def, 'cpp');
      if (!repeated) {
        expect(parts, def.id).not.toContainEqual({ repeat: true });
      }
    }
  });

  it('keeps the Friendly layout for a C++ label that stands for one form only', () => {
    const def = catalogBlock('math.fn');
    expect(def).toBeDefined();
    if (def === undefined) {
      return;
    }
    expect(hasFullCppLabel(def)).toBe(false);
    expect(blockLabelParts(def, 'cpp')).toBe(def.labelParts);
    // Statement inputs need not be named: `{ … }` stands for them.
    const repeat = catalogBlock('control.repeat');
    expect(repeat !== undefined && hasFullCppLabel(repeat)).toBe(true);
  });

  it('lists the parts a C++ label leaves out', () => {
    expect(
      partsMissingFromCppLabel({
        label: { friendly: '%FN of %VALUE', cpp: 'std::round(%VALUE)' },
        fields: [{ name: 'FN' }],
        inputs: [{ name: 'VALUE' }],
        statements: [],
      } as unknown as Parameters<typeof partsMissingFromCppLabel>[0]),
    ).toEqual(['FN']);
  });

  it('shows each operator in the C++ mode and keeps the Friendly text otherwise', () => {
    expect(optionLabel('math.compare', 'OP', 'le', '≤', 'cpp')).toBe('<=');
    expect(optionLabel('math.compare', 'OP', 'le', '≤', 'friendly')).toBe('≤');
    expect(optionLabel('var.change', 'OP', 'add', 'by', 'cpp')).toBe('+=');
    expect(optionLabel('io.print', 'SEP', 'none', 'no separator', 'cpp')).toBe('no separator');
    expect(optionLabel('math.compare', 'OP', 'toString', 'x', 'cpp')).toBe('x');
  });

  it('covers every operator menu and every math function menu (w4-appearance-expert.md §6.1)', () => {
    const operators = [
      'math.arithmetic.OP',
      'math.compare.OP',
      'logic.operation.OP',
      'var.change.OP',
    ];
    const functions = BLOCK_DEFS.flatMap((def) =>
      def.fields
        .filter((field) => field.kind === 'dropdown' && field.name === 'FN')
        .map((field) => `${def.id}.${field.name}`),
    );
    expect(functions).toEqual(
      expect.arrayContaining(['math.fn.FN', 'math.fn_two.FN', 'math.minmax.FN']),
    );
    for (const key of [...operators, ...functions]) {
      expect(Object.hasOwn(CPP_OPTION_LABELS, key), key).toBe(true);
    }
    expect(optionLabel('math.fn', 'FN', 'sqrt', 'square root', 'cpp')).toBe('std::sqrt');
    expect(optionLabel('math.fn', 'FN', 'floor', 'round down', 'friendly')).toBe('round down');
  });

  it('has a C++ text for every option of the menus it covers', () => {
    for (const [key, table] of Object.entries(CPP_OPTION_LABELS)) {
      const dot = key.lastIndexOf('.');
      const def = catalogBlock(key.slice(0, dot));
      const field = def?.fields.find((candidate) => candidate.name === key.slice(dot + 1));
      expect(field, key).toBeDefined();
      for (const [, value] of field?.options ?? []) {
        expect(Object.hasOwn(table, value), `${key}=${value}`).toBe(true);
      }
    }
  });
});

describe('the editor mode', () => {
  beforeEach(() => {
    resetAppStore();
  });

  it('is Friendly, basic and C++20 before anything is read', () => {
    const current = editorMode(useAppStore.getState());
    expect(current).toEqual({
      labels: 'friendly',
      showAdvanced: false,
      standard: 'c++20',
      toolchain: null,
    });
    expect(modeKey(current)).toBe('friendly|basic|c++20|unknown');
  });

  it('follows the settings, the project and the toolchain a build would use', () => {
    const { actions } = useAppStore.getState();
    actions.setSettings({
      value: settingsFixture({
        editor: { blockLabels: 'cpp', showAdvanced: false },
        newProject: { standard: 'c++23' },
      }),
    });
    expect(editorMode(useAppStore.getState())).toMatchObject({ labels: 'cpp', standard: 'c++23' });

    const document = documentFixture();
    document.project.language.standard = 'c++17';
    document.project.options.showAdvanced = true;
    actions.setProject(projectFixture({ document }));
    actions.setToolchains({ list: [toolchainFixture()] });
    const current = editorMode(useAppStore.getState());
    expect(current).toMatchObject({ labels: 'cpp', showAdvanced: true, standard: 'c++17' });
    expect(current.toolchain).toEqual(toolchainFixture().capabilities);
    expect(modeKey(current)).toMatch(/^cpp\|advanced\|c\+\+17\|(fmt|nofmt)$/);
  });

  it('shows advanced blocks when the machine setting asks, whatever the project says', () => {
    const { actions } = useAppStore.getState();
    actions.setSettings({
      value: settingsFixture({ editor: { blockLabels: 'friendly', showAdvanced: true } }),
    });
    actions.setProject(projectFixture());
    expect(editorMode(useAppStore.getState()).showAdvanced).toBe(true);
  });

  it('changes its key with each part', () => {
    const base = mode();
    const keys = new Set([
      modeKey(base),
      modeKey({ ...base, labels: 'cpp' }),
      modeKey({ ...base, showAdvanced: true }),
      modeKey({ ...base, standard: 'c++23' }),
      modeKey({ ...base, toolchain: { ...CAPABLE, stdFormat: false } }),
      modeKey({ ...base, toolchain: null }),
    ]);
    expect(keys.size).toBe(6);
    // Capabilities the gate does not use do not change it.
    expect(modeKey({ ...base, toolchain: { ...CAPABLE, sarif: false } })).toBe(modeKey(base));
  });
});
