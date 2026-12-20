//! The state the exports keep between calls: the analysis behind the last
//! update.
//!
//! The editor runs [`Session::update`] after every edit (debounced) and then
//! asks about the same document many times: the symbols for a dropdown, the
//! code of the blocks being copied. A [`Session`] keeps the last update's
//! analysis, so those answers never re-run the pipeline. The WebAssembly
//! exports use one session per instance (a thread-local in `lib.rs`); native
//! callers and tests create their own.
//!
//! What is kept is the analysis of the last document that **loaded**: an
//! update whose document does not load keeps it, just as the editor keeps
//! showing the last good preview then (06 §6.13), so the scope query answers
//! about the document on screen; before the first good update it has no
//! answer (`None`, `null` from the export).
//!
//! The clipboard functions are given the document they work on, and are
//! always right about it (docs/plans/m3-contracts/worker.md §5). While the
//! preview runs in its worker this instance previews nothing, so the editor
//! also passes what it already holds about the document: for a copy, the
//! applied preview's code ([`Reuse`]), which the copy cuts its text from
//! when the content hash (05 §5.11) and the indent width match; for a
//! paste, the scope index's answer at the target ([`Visible`]), which the
//! paste binds against when the content hash matches. Either way nothing is
//! analysed. Otherwise a function uses the kept preview's analysis when
//! that preview has the document's content hash, and else analyses the
//! document and keeps that one analysis, keyed by content hash and indent
//! width, so a duplicate (a copy and a paste of one document), or several
//! pastes into an unchanged document, analyse once.

use b2c_codegen::CodegenOptions;
use b2c_ir::{BlockId, Diagnostic, SymbolInfo};
use b2c_lang::Analysis;
use b2c_model::{Block, Document};

use crate::args::{PasteTarget, Reuse, Visible};
use crate::clipboard::{self, Unresolved, VisibleSymbol};
use crate::error::{FacadeError, Failure};
use crate::facade::{self, Preview, Update};
use crate::options::{IndentWidth, PreviewOptions};
use crate::scope;

/// What a session keeps from the last update whose document loaded.
#[derive(Debug, Clone)]
struct LastPreview {
    /// The content hash of the previewed document.
    content_hash: [u8; 32],
    /// The analysis of the resolved document.
    analysis: Analysis,
    /// The options its code was generated with, for the clipboard's code:
    /// a copy sets their indent width to its own (the analysis does not
    /// depend on it).
    codegen_options: CodegenOptions,
}

/// The analysis the clipboard functions made themselves, for a document no
/// preview matched.
#[derive(Debug, Clone)]
struct ClipboardAnalysis {
    /// The content hash of the analysed document.
    content_hash: [u8; 32],
    /// The indent width of [`Self::codegen_options`].
    indent_width: IndentWidth,
    /// The analysis of the resolved document.
    analysis: Analysis,
    /// The options to generate its code with, at that indent width.
    codegen_options: CodegenOptions,
}

/// One editor's compiler core: the preview and the questions that are
/// answered from the last update's analysis.
#[derive(Debug, Clone, Default)]
pub struct Session {
    last: Option<LastPreview>,
    /// The one analysis the clipboard functions keep (see the module docs);
    /// dropped by an update whose document loads, whose analysis is kept
    /// instead.
    clipboard: Option<ClipboardAnalysis>,
    /// How many documents the clipboard functions have analysed.
    analyses: u64,
    /// The indent width of the last preview: the key of an analysis a paste
    /// makes (the default before any preview).
    options: PreviewOptions,
}

/// The result of [`Session::clipboard_make`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardMade {
    /// The canonical clipboard payload (05 §5.12), for
    /// `application/x-blocks2cpp+json`.
    pub payload: String,
    /// The C++ of the copied blocks, for `text/plain`; `None` when none of
    /// them produce code (disabled or loose blocks).
    pub text: Option<String>,
}

/// The result of [`Session::paste_prepare`].
#[derive(Debug, Clone, PartialEq)]
pub struct Pasted {
    /// The blocks to insert at the target, in order: fresh block IDs, fresh
    /// IDs for the symbols they declare, references re-bound at the target.
    /// They have no canvas position. For a canvas target a copied loose
    /// stack stays one block with a `stack` (ADR-0011); for a target in or
    /// after a block, every block's `stack` is moved out to follow it, so
    /// none has one (a nested block with a `stack` is `B2C-E0139`) and the
    /// blocks can be inserted as they are.
    pub blocks: Vec<Block>,
    /// The references that found nothing to bind to; they still refer to
    /// their original symbols.
    pub unresolved: Vec<Unresolved>,
    /// What upgrading the blocks reported (05 §5.7): a `B2C-E0603` for each
    /// block that could not be upgraded, and, for a payload from a newer
    /// catalog, a `B2C-E0602` for each block with something this catalog
    /// does not know; then one `B2C-E0201` per unresolved reference, naming
    /// the original.
    pub diagnostics: Vec<Diagnostic>,
}

impl Session {
    /// A session with no preview yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the document once and returns its preview and the hash of its
    /// canonical text ([`facade::update_document`]), and keeps its analysis
    /// for the other questions.
    ///
    /// A document that does not load gives the loader's problems and changes
    /// nothing that was kept: the scope query and the clipboard go on
    /// answering about the last document that loaded, which is the one the
    /// editor still shows.
    pub fn update(&mut self, document_json: &str, options: &PreviewOptions) -> Update {
        self.options = *options;
        match facade::run_update(document_json.as_bytes(), *options) {
            Ok((run, text_hash)) => {
                self.clipboard = None;
                self.last = Some(LastPreview {
                    content_hash: run.content_hash,
                    analysis: run.analysis,
                    codegen_options: run.codegen_options,
                });
                Update {
                    preview: run.preview,
                    text_hash: Some(text_hash),
                }
            }
            Err(error) => Update {
                preview: Preview::load_failed(error.diagnostics),
                text_hash: None,
            },
        }
    }

    /// The scope index of the kept analysis (`crate::scope_index`), or
    /// `None` before an update whose document loaded: the same answers as
    /// [`Self::symbols_in_scope`] for the document on screen, as JSON text.
    pub fn scope_index(&self) -> Option<String> {
        let last = self.last.as_ref()?;
        Some(crate::scope_index::encode(
            &last.analysis,
            &b2c_model::hex(&last.content_hash),
        ))
    }

    /// Whether a preview's analysis is kept.
    pub fn has_preview(&self) -> bool {
        self.last.is_some()
    }

    /// The symbols visible at a block of the last previewed document
    /// ([`Analysis::scope_at`], 06 §6.5): with `input` `None` or a value
    /// input, what is visible at the block; with a statement input, what is
    /// visible at the start of that list. A disabled block in a list or input
    /// the analyser reaches answers for its position, a block nested in it
    /// like it, and a parked block with the parked scope of its module.
    /// Sorted by name, then ID.
    ///
    /// `None` when the kept analysis has no answer for the block: there is no
    /// preview, the previewed document does not have the block (the editor
    /// added it since), or it is nested too deeply. `Some` with an empty list
    /// means that nothing is visible there.
    pub fn symbols_in_scope(&self, block: &str, input: Option<&str>) -> Option<Vec<SymbolInfo>> {
        let last = self.last.as_ref()?;
        let block = BlockId::new(block).ok()?;
        last.analysis.scope_at(&block, input)
    }

    /// How many documents the clipboard functions ([`Self::clipboard_make`],
    /// [`Self::paste_prepare`]) have analysed since the session was made:
    /// neither analyses when the editor's [`Reuse`] or [`Visible`] matches,
    /// or the kept preview or the clipboard's own analysis has the
    /// document's content hash.
    pub fn clipboard_analyses(&self) -> u64 {
        self.analyses
    }

    /// The analysis of a loaded document whose content hash is `hash`, and
    /// the options to generate its code with at `indent_width`: the kept
    /// preview's when it has that content hash (at that width), else
    /// the clipboard's own when it has that content hash and, if
    /// `indent_width` is given, that width; otherwise the document is
    /// analysed and that analysis is kept instead, keyed by `hash` and the
    /// width (the last preview's when none is given).
    fn analysis_for(
        &mut self,
        document: &Document,
        hash: [u8; 32],
        indent_width: Option<IndentWidth>,
    ) -> (&Analysis, &CodegenOptions) {
        let wanted = indent_width.unwrap_or(self.options.indent_width);
        if let Some(last) = self.last.as_mut().filter(|last| last.content_hash == hash) {
            last.codegen_options.indent_width = wanted.spaces();
            return (&last.analysis, &last.codegen_options);
        }
        let kept = match self.clipboard.take() {
            Some(kept)
                if kept.content_hash == hash
                    && indent_width.is_none_or(|width| kept.indent_width == width) =>
            {
                kept
            }
            _ => {
                let (resolved, _, analysis) = facade::analyse(document);
                let codegen_options =
                    facade::codegen_options(&resolved.project.name, PreviewOptions { indent_width: wanted });
                self.analyses = self.analyses.saturating_add(1);
                ClipboardAnalysis {
                    content_hash: hash,
                    indent_width: wanted,
                    analysis,
                    codegen_options,
                }
            }
        };
        let kept = self.clipboard.insert(kept);
        (&kept.analysis, &kept.codegen_options)
    }

    /// Copies blocks: the clipboard payload and the blocks' C++.
    ///
    /// `blocks` are block IDs of the document in copy order; a listed block
    /// inside another listed block is copied once, as part of it, and a
    /// top-level block keeps its loose stack. The payload holds copies
    /// without canvas positions, and `refs` for the symbols they use but do
    /// not declare (see [`crate::clipboard`] for the names). The payload is
    /// checked with [`b2c_model::load_clipboard`] before it is returned, so
    /// what is copied can always be pasted.
    ///
    /// The C++ is the document's code at `options`' indent width, cut by
    /// whole blocks (see `cut.rs`). With a `reuse` of this document's
    /// content hash at that indent width (the editor's applied preview) it
    /// is cut from `reuse`'s files and source map, and nothing is analysed or
    /// generated; a range that does not fit the files is skipped. Otherwise
    /// `reuse` is ignored and the code is generated again from the kept
    /// preview's analysis when that preview has this content hash, and
    /// otherwise from the clipboard's own analysis of the document, made
    /// once per content hash and indent width (see the module docs). The
    /// same document and width always give the same text.
    ///
    /// # Errors
    /// [`Failure::Diagnostics`] when the document does not load, or when the
    /// payload would not load either (for example a copy of a whole document
    /// near the 32 MiB limit, whose payload is larger); [`Failure::Error`]
    /// with [`FacadeError::InvalidArguments`] when an ID is not a block of the
    /// document.
    pub fn clipboard_make(
        &mut self,
        document_json: &str,
        blocks: &[BlockId],
        options: &PreviewOptions,
        reuse: Option<&Reuse>,
    ) -> Result<ClipboardMade, Failure> {
        let document = b2c_model::load(document_json.as_bytes())?;
        let copies = clipboard::select(&document, blocks)?;
        let top: Vec<BlockId> = copies.iter().map(|block| block.id.clone()).collect();
        let payload = b2c_model::to_canonical_clipboard_json(&clipboard::payload(&document, copies));
        b2c_model::load_clipboard(payload.as_bytes())?;

        let hash = b2c_model::content_hash(&document);
        let generated;
        let (files, source_map) = if let Some(reuse) =
            reuse.filter(|reuse| reuse.content_hash == hash && reuse.indent_width == options.indent_width)
        {
            (&reuse.files, &reuse.source_map)
        } else {
            let (analysis, codegen_options) = self.analysis_for(&document, hash, Some(options.indent_width));
            generated = b2c_codegen::generate_with_report(&analysis.program, codegen_options).project;
            (&generated.files, &generated.source_map)
        };
        let text = crate::cut::cut_blocks(files, source_map, &top);
        Ok(ClipboardMade { payload, text })
    }

    /// Prepares a clipboard payload for pasting into a document.
    ///
    /// The payload is validated with [`b2c_model::load_clipboard`] (the
    /// same parser, limits and codes as a project file), and its blocks are
    /// upgraded like those of a loaded project
    /// (`b2c_catalog::upgrade_clipboard`, 05 §5.7). Its blocks get
    /// fresh block IDs, none of them used in the document; a symbol they
    /// declare keeps its ID when the document declares no symbol with it
    /// (a cut declaration pasted again, so the references the document
    /// still holds bind to it; w3-modules.md §6 W3M-D12 (b)), and gets a
    /// fresh one otherwise ([`b2c_model::remap_ids_keeping_free`] with
    /// [`b2c_model::SeededIds`] from `seed`). References to other symbols are
    /// bound again by qualified name and kind among the symbols visible at
    /// `target` (see [`crate::clipboard`] for the target and binding
    /// rules); those that find nothing stay references to their original
    /// symbols and are reported as unresolved, with a `B2C-E0201` naming the
    /// original. When no visible symbol has the recorded name, a reference
    /// whose original symbol is visible at the target with the same kind
    /// keeps it, even if it was renamed since the copy.
    ///
    /// The symbols visible at `target` are `visible`'s when it was made for
    /// a document with this content hash (the editor's scope index answered
    /// for this target), and nothing is analysed; otherwise `visible` is
    /// ignored and they come from the kept preview's analysis when that
    /// preview has this content hash, and else from the clipboard's own
    /// analysis of the document, made once per content hash (see the module
    /// docs).
    ///
    /// For a target in or after a block (`target.block` set), each block
    /// with a loose `stack` is followed by its stacked blocks and loses the
    /// `stack`, so the result can be inserted into a statement list as it is;
    /// for the canvas the stack is kept (see [`Pasted::blocks`]).
    ///
    /// # Errors
    /// [`Failure::Diagnostics`] when the payload or the document does not
    /// load; [`Failure::Error`] with [`FacadeError::InvalidArguments`] when
    /// the target's module or block is not in the document, or
    /// [`FacadeError::Internal`] when no fresh IDs could be made.
    pub fn paste_prepare(
        &mut self,
        clipboard_text: &str,
        document_json: &str,
        target: &PasteTarget,
        seed: [u8; 32],
        visible: Option<&Visible>,
    ) -> Result<Pasted, Failure> {
        let payload = b2c_model::load_clipboard(clipboard_text.as_bytes())?;
        let document = b2c_model::load(document_json.as_bytes())?;
        let module = document
            .modules
            .iter()
            .find(|module| module.id == target.module)
            .ok_or_else(|| {
                FacadeError::InvalidArguments(format!(
                    "the paste target's module {} is not in the document",
                    target.module
                ))
            })?;
        if let Some(id) = &target.block
            && scope::find_block(&module.workspace.blocks, id).is_none()
        {
            return Err(FacadeError::InvalidArguments(format!(
                "the paste target's block {id} is not in module {}",
                target.module
            ))
            .into());
        }

        let mut blocks = payload.blocks;
        // Fresh IDs must not be used in the document, and must not be one
        // that the payload refers to without declaring it: an unresolved
        // reference would otherwise find a pasted declaration by accident.
        let mut taken = b2c_model::used_ids(&document);
        taken.extend(
            b2c_model::outside_refs(&blocks)
                .iter()
                .map(|sym| sym.as_str().to_owned()),
        );
        taken.extend(payload.refs.keys().map(|sym| sym.as_str().to_owned()));
        // A declared symbol whose ID no one uses keeps it (a cut and paste,
        // W3M-D12 (b)); the taken set holds every ID the document declares.
        b2c_model::remap_ids_keeping_free(&mut blocks, &taken, &mut b2c_model::SeededIds::new(seed))
            .map_err(|error| FacadeError::Internal(format!("no fresh IDs for the pasted blocks: {error}")))?;
        // Upgraded after the new IDs, so its diagnostics name the pasted blocks.
        let mut copied = b2c_model::Clipboard {
            catalog: payload.catalog.clone(),
            blocks,
            refs: std::collections::BTreeMap::new(),
        };
        let upgrade = b2c_catalog::upgrade_clipboard(&mut copied, b2c_catalog::core_catalog());
        let mut blocks = copied.blocks;

        let hash = b2c_model::content_hash(&document);
        let analysed: Vec<VisibleSymbol>;
        let visible: &[VisibleSymbol] =
            if let Some(known) = visible.filter(|visible| visible.content_hash == hash) {
                &known.symbols
            } else {
                let (analysis, _) = self.analysis_for(&document, hash, None);
                let symbols = scope::visible_at(
                    analysis,
                    &target.module,
                    target.block.as_ref(),
                    target.input.as_deref(),
                );
                let mut lean = Vec::with_capacity(symbols.len());
                for info in symbols {
                    lean.push(VisibleSymbol::of(info));
                }
                analysed = lean;
                &analysed
            };
        let outside = b2c_model::outside_refs(&blocks);
        let declared = clipboard::declarations(&document);
        let binding = clipboard::rebind(
            &outside,
            &payload.refs,
            &clipboard::Target {
                visible,
                declared: &declared,
                module: &target.module,
            },
        );
        b2c_model::rewrite_refs(&mut blocks, &binding.rebound);
        let mut diagnostics = upgrade.diagnostics;
        diagnostics.extend(clipboard::unresolved_diagnostics(
            &blocks,
            &binding.unresolved,
            &payload.refs,
            &target.module,
        ));
        if target.block.is_some() {
            // Inside or after a block: no block can keep a loose stack there.
            blocks = clipboard::unstack(blocks);
        }
        Ok(Pasted {
            blocks,
            unresolved: binding.unresolved,
            diagnostics,
        })
    }
}
