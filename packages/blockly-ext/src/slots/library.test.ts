import { describe, expect, it } from 'vitest';

import { BLOCK_DEFS } from '../generated/catalog';
import {
  LIBRARY_FUNCTIONS,
  LIBRARY_MEMBERS,
  LIBRARY_TYPES,
  isLibraryMember,
  isLibraryName,
} from './library';

describe('the library table', () => {
  it('names only blocks, and dropdown options, of the catalog', () => {
    for (const entry of [...LIBRARY_FUNCTIONS, ...LIBRARY_MEMBERS]) {
      const block = BLOCK_DEFS.find((def) => def.id === entry.block);
      expect(block, entry.name).toBeDefined();
      if (entry.option !== undefined) {
        const field = block?.fields.find((f) => f.name === 'FN');
        const values = (field?.options ?? []).map((option) => option[1]);
        expect(values, entry.name).toContain(entry.option);
        expect(entry.name).toBe(`std::${entry.option}`);
      }
    }
  });

  it('covers every option of the blocks it names by their function dropdown', () => {
    for (const id of ['math.fn', 'math.fn_two', 'math.minmax']) {
      const field = BLOCK_DEFS.find((def) => def.id === id)?.fields.find((f) => f.name === 'FN');
      for (const option of field?.options ?? []) {
        expect(isLibraryName(`std::${option[1]}`), `${id} ${option[1]}`).toBe(true);
      }
    }
  });

  it('keeps free functions qualified and members plain, each once', () => {
    const names = LIBRARY_FUNCTIONS.map((entry) => entry.name);
    expect(new Set(names).size).toBe(names.length);
    expect(names.every((name) => /^std::[a-z][a-z0-9_]*$/u.test(name))).toBe(true);
    const members = LIBRARY_MEMBERS.map((entry) => entry.name);
    expect(new Set(members).size).toBe(members.length);
    expect(members.every((name) => /^[a-z][a-z0-9_]*$/u.test(name))).toBe(true);
    expect(LIBRARY_TYPES).toEqual(['std::string']);
    expect(isLibraryName('std::string')).toBe(true);
    expect(isLibraryName('std::cout')).toBe(false);
    expect(isLibraryName('sqrt')).toBe(false);
    expect(isLibraryMember('size')).toBe(true);
    expect(isLibraryMember('reserve')).toBe(false);
    expect(isLibraryMember('std::sqrt')).toBe(false);
  });
});
