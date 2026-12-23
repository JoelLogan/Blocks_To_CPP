/**
 * Declarations for `#glue` (pkg/glue.js), the JavaScript glue that `wasm-bindgen --target web`
 * generates for crates/b2c-core-wasm, so that type checking works without a build.
 *
 * scripts/build.mjs wraps the generated module in `createGlue()` so that every instance gets its
 * own glue state (the generated module keeps one instance in module-level variables). The build
 * fails when the crate's exports differ from the functions below (`EXPECTED_EXPORTS` in the build
 * script): change both together.
 */

/** The glue of one WebAssembly instance of the compiler core. */
export interface Glue {
  /**
   * Instantiates the compiled module for this glue. Call it once, before any other function;
   * later calls do nothing.
   */
  init(options: { module_or_path: WebAssembly.Module }): Promise<unknown>;
  /** `b2c_core_wasm::version`. */
  version(): string;
  /** `b2c_core_wasm::load`. */
  load(bytes: Uint8Array): string;
  /** `b2c_core_wasm::canonical`. */
  canonical(document_json: string): string;
  /** `b2c_core_wasm::update`. */
  update(document_json: string, options_json: string): string;
  /** `b2c_core_wasm::symbols_in_scope`: a JSON list, or `null` for no answer. */
  symbols_in_scope(block_id: string, input?: string | null): string;
  /**
   * `b2c_core_wasm::scope_index`: the scope index of the last update whose document loaded, or
   * `null` before one.
   */
  scope_index(): string;
  /** `b2c_core_wasm::conversion_table`. */
  conversion_table(): string;
  /** `b2c_core_wasm::clipboard_make`. */
  clipboard_make(
    document_json: string,
    block_ids_json: string,
    options_json: string,
    reuse_json?: string | null,
  ): string;
  /**
   * `b2c_core_wasm::slot_parse`: one expression slot parsed on its own (no session), as the
   * analysis parses it (docs/plans/m3-contracts/expr-slots.md §2.2).
   */
  slot_parse(request_json: string): string;
  /**
   * `b2c_core_wasm::quick_line`: one Quick Insert line read as a statement block (no session),
   * its expressions parsed as slots (docs/plans/m3-contracts/expr-slots.md §2.4).
   */
  quick_line(request_json: string): string;
  /** `b2c_core_wasm::paste_prepare`. */
  paste_prepare(
    clipboard_text: string,
    document_json: string,
    target_json: string,
    seed_hex: string,
    visible_json?: string | null,
  ): string;
}

/** Creates fresh glue state, not yet bound to an instance. */
export function createGlue(): Glue;
