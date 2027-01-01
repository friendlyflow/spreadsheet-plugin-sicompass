//! The spreadsheet plugin.
//!
//! A sicompass plugin: a program sicompass starts (`src/main.rs`), with the
//! user's rights. It is the text editor's way of working, for spreadsheets.
//!
//! # The folder view
//!
//! It opens on a folder (the `spreadsheetPath` setting, the home folder at
//! first) and lists its folders and spreadsheets: `.ff` files, which it reads
//! and writes, and `.ods`, `.xlsx` and `.xls` files, which it only reads.
//! Left stops at that folder. Ctrl+A and Ctrl+I make a spreadsheet (a name)
//! or a folder (a name ending in `:`), `i` renames, and Ctrl+D moves to the
//! trash, which Ctrl+Z undoes. Rows are the text editor's: `<dir>` and
//! `<file>`, the name in an `<input>`, every one an Obj so Right opens it.
//!
//! # Inside a file
//!
//! Right goes into a file, shown as a `.ff` tree exactly as the text editor
//! shows one ([`ff::with_meta`] over [`ff::FfDoc::to_ffon`]): a `meta`
//! row with the level's hash, then a row per node, `<input><src=N>…</input>`,
//! an Obj for a branch. A spreadsheet's tree is sheets, columns in order, and
//! cells in row order, a cell's first child its comment ([`sheet`]). The rows
//! show what was typed, formulas included. Their values are worked out only
//! for the grid.
//!
//! Editing is the text editor's `.ff` editing, so the plugin declares its
//! semantics (`has_editor_semantics`): `<src=N>` names a node, Ctrl+I and
//! Ctrl+A send `<srcins=M>`, and the app calls [`Plugin::commit_edit`] and
//! [`Plugin::delete_item`]. The tree is edited in place and written whole, so
//! nodes the user did not touch are never rewritten.
//!
//! # The grid
//!
//! `d` shows a sheet as cells ([`render`]), with the values, and only reads.
//! Enter on a cell, or Escape, leaves it and puts the list cursor on that
//! cell, through a `SelectPath` queued in `leave_dashboard`.

pub mod book;
pub mod desktop;
pub mod files;
pub mod formula;
pub mod localize;
pub mod render;
pub mod sheet;

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use sicompass_sdk::ff::{self, Node};
use sicompass_sdk::ffon::FfonElement;
use sicompass_sdk::fs_snapshot;
use sicompass_sdk::plugin::{
    DashboardKind, DashboardRequest, Descriptor, Frame, Key, Keysym, Mouse, MouseButton, MouseKind,
    NavigationRequest, Palette, Plugin, PollResult, ProviderOp, Rule,
};
use sicompass_sdk::tags;
use sicompass_sdk::timeline::FsSideEffect;

use book::Book;
use desktop::{Desktop, HostDesktop};
use formula::{CellRef, column_name};
use render::Layout;

pub const CMD_ADD_COMMENT: &str = "add comment";
pub const CMD_REMOVE_COMMENT: &str = "remove comment";
pub const CMD_SAVE_AS_FF: &str = "save as .ff";

/// A node inserted into or deleted from a file, its subtree in the payload.
const OP_INSERT: &str = "spreadsheet.insert";
const OP_DELETE: &str = "spreadsheet.delete";
/// A file or folder moved to the trash, with a snapshot to bring it back.
const OP_TRASH: &str = "spreadsheet.trash";

/// The `meta` row of a level inside a file, where a node's position would
/// be in [`Spreadsheet::inner`].
const META: usize = usize::MAX - 1;

/// The grid: which file and sheet it shows, and where its cursor is.
struct Grid {
    book: Book,
    sheet: usize,
    cursor: CellRef,
    layout: Layout,
    /// How many rows the last frame had, for its [`render::rules`].
    rows: u16,
}

pub struct Spreadsheet {
    desktop: Box<dyn Desktop>,
    /// The folder the plugin opens on, and that Left stops at.
    root: PathBuf,
    /// The folder the list is in.
    dir: PathBuf,
    /// The file the list is in, if it is in one.
    file: Option<Book>,
    /// Inside the file: the child positions from its root to the node whose
    /// children the list shows, [`META`] last when it is in a meta.
    inner: Vec<usize>,
    path_str: String,

    error: Option<String>,
    announcement: Option<String>,
    refresh: bool,
    timeline: Vec<ProviderOp>,
    navigation: Option<NavigationRequest>,

    grid: Option<Grid>,
    entry_path: Vec<usize>,
    palette: Palette,
    dashboard_request: Option<DashboardRequest>,
    /// A frame's size, so PageUp and PageDown move by what is shown.
    page_rows: usize,
}

impl Spreadsheet {
    /// A spreadsheet that opens on `root`, trashing through `desktop`.
    pub fn new_at(root: PathBuf, desktop: Box<dyn Desktop>) -> Self {
        let mut s = Spreadsheet {
            desktop,
            dir: root.clone(),
            root,
            file: None,
            inner: Vec::new(),
            path_str: String::new(),
            error: None,
            announcement: None,
            refresh: false,
            timeline: Vec::new(),
            navigation: None,
            grid: None,
            entry_path: Vec::new(),
            palette: render::default_palette(),
            dashboard_request: None,
            page_rows: 10,
        };
        s.sync_path_str();
        s
    }

    /// Open on another folder, from the top.
    fn set_root(&mut self, root: PathBuf) {
        self.dir = root.clone();
        self.root = root;
        self.file = None;
        self.inner.clear();
        self.grid = None;
        self.sync_path_str();
    }

    /// The path the app keeps for this tab (`path_is_filesystem`): the folder
    /// or file as a real path, then `@N` for each child position inside the
    /// file (`@m` for a meta). A restored tab walks it back with
    /// `set_current_path`, and finds each row through
    /// `fetch_subtree_parent_key`.
    fn sync_path_str(&mut self) {
        let mut path = match &self.file {
            Some(book) => book.path.clone(),
            None => self.dir.clone(),
        };
        for &pos in &self.inner {
            path.push(if pos == META {
                "@m".to_owned()
            } else {
                format!("@{pos}")
            });
        }
        self.path_str = path.to_string_lossy().into_owned();
    }

    fn at_root(&self) -> bool {
        self.file.is_none() && self.dir == self.root
    }

    fn say(&mut self, text: String) {
        self.announcement = Some(text);
    }

    fn fail(&mut self, key: &str, args: &[(&str, String)]) -> bool {
        self.error = Some(t(key, args));
        false
    }

    // ---- Rows ---------------------------------------------------------------

    /// The folders and spreadsheets in `dir`, as the text editor lists a
    /// folder. An empty folder has no rows, so the app offers its own `i`.
    fn folder_rows(dir: &Path) -> std::io::Result<Vec<FfonElement>> {
        Ok(files::list(dir)?
            .into_iter()
            .map(|e| {
                let marker = if e.is_dir { "<dir>" } else { "<file>" };
                FfonElement::new_obj(format!(
                    "{marker}{}",
                    tags::format_input(&tags::escape(&e.name))
                ))
            })
            .collect())
    }

    /// The rows of the level `inner` inside the open file, as the text
    /// editor shows a `.ff` level.
    fn file_rows(&self, inner: &[usize]) -> Vec<FfonElement> {
        let Some(book) = &self.file else {
            return Vec::new();
        };
        if let Some((&META, owner)) = inner.split_last() {
            let Some(hash) = book.doc.hash_hex(owner) else {
                return Vec::new();
            };
            return vec![FfonElement::new_str(tags::escape(&t(
                "spreadsheet-ff-sha256",
                &[("hash", hash)],
            )))];
        }
        if book.doc.node_at(inner).is_none() {
            return Vec::new();
        }
        // One level at a time, its branches closed until they are opened: a
        // sheet from an office file can hold a column of a million cells, and
        // handing the app every row below this level at every fetch held it up
        // for as long as building them took.
        let mut rows = vec![FfonElement::new_obj(tags::format_meta(&t(
            "spreadsheet-ff-meta",
            &[],
        )))];
        rows.extend(book.doc.level_to_ffon(inner));
        rows
    }

    // ---- Opening and closing ------------------------------------------------

    fn open_file(&mut self, path: &Path) -> bool {
        match Book::open(path) {
            Ok(book) => {
                // Said where the user can see it: what they read is not the
                // whole file.
                let left_out: Vec<String> = book
                    .left_out
                    .iter()
                    .map(|l| {
                        t(
                            "spreadsheet-left-out",
                            &[
                                ("file", file_name(path)),
                                ("cells", l.cells.to_string()),
                                ("row", l.after_row.to_string()),
                                ("sheet", l.sheet.clone()),
                            ],
                        )
                    })
                    .collect();
                if !left_out.is_empty() {
                    self.error = Some(left_out.join(". "));
                }
                self.file = Some(book);
                self.inner.clear();
                true
            }
            Err(err) => self.fail(
                "spreadsheet-error-open",
                &[("file", file_name(path)), ("err", err)],
            ),
        }
    }

    /// The node path one level below `inner` that `segment` names, the way the
    /// text editor finds it: the path's own `@N`, the meta, a child whose
    /// content is the segment, the `<src=N>` the app passes along, or a child
    /// whose content reads the same. A segment that names nothing still takes
    /// a level, so `pop_path` stays in step.
    fn child_path(&self, segment: &str) -> Vec<usize> {
        let mut path = self.inner.clone();
        if segment == "@m" {
            path.push(META);
            return path;
        }
        if let Some(pos) = segment.strip_prefix('@').and_then(|p| p.parse().ok()) {
            path.push(pos);
            return path;
        }
        let Some(book) = &self.file else {
            path.push(usize::MAX);
            return path;
        };
        let inner = tags::extract_input(segment).unwrap_or_else(|| segment.to_owned());
        let clean = tags::strip_display(segment);
        // The meta row has no `<src=N>`: every node does.
        if tags::extract_src(&inner).is_none() && clean == t("spreadsheet-ff-meta", &[]) {
            path.push(META);
            return path;
        }
        let level = book.doc.node_at(&self.inner);
        // The app may send a node through `strip_display`, and `<src=5>x`
        // still reads like a row then. A child called that is the one it means.
        if let Some(pos) = level.and_then(|p| p.children.iter().position(|c| c.content == segment))
        {
            path.push(pos);
            return path;
        }
        if let Some(found) = tags::extract_src(&inner).and_then(|(n, _)| book.doc.path_of(n))
            && found.len() == self.inner.len() + 1
            && found.starts_with(&self.inner)
        {
            return found;
        }
        let pos = level
            .and_then(|p| p.children.iter().position(|c| c.content == clean))
            .unwrap_or(usize::MAX);
        path.push(pos);
        path
    }

    /// Inside a file, in a level that holds nodes (not a meta).
    fn in_nodes(&self) -> bool {
        self.file.is_some() && self.inner.last() != Some(&META)
    }

    // ---- Editing a file -------------------------------------------------------

    fn save(&mut self) -> bool {
        let Some(book) = &self.file else {
            return false;
        };
        book.changed();
        match book.save() {
            Ok(()) => {
                self.refresh = true;
                true
            }
            Err(e) => {
                let file = file_name(&book.path);
                self.fail(
                    "spreadsheet-error-save",
                    &[("file", file), ("err", e.to_string())],
                )
            }
        }
    }

    /// The open file, if it may be written. Says why not when it may not.
    fn writable(&mut self) -> bool {
        match &self.file {
            Some(book) if book.read_only => {
                let file = file_name(&book.path);
                self.fail("spreadsheet-error-read-only", &[("file", file)])
            }
            Some(_) => self.in_nodes(),
            None => false,
        }
    }

    fn insert_node(&mut self, parent: Vec<usize>, pos: usize, node: Node) -> bool {
        let Some(book) = self.file.as_mut() else {
            return false;
        };
        if book.doc.insert(&parent, pos, node.clone()).is_err() {
            return false;
        }
        let path = book.path.clone();
        if !self.save() {
            return false;
        }
        self.record_node(
            OP_INSERT,
            &path,
            &parent,
            pos,
            &node,
            "spreadsheet-op-insert",
        );
        true
    }

    /// `commit_edit` inside a file: the text editor's `.ff` editing.
    fn edit_file(&mut self, old_inner: &str, text: &str, taken_out: bool) -> bool {
        if !self.writable() {
            return false;
        }
        // Node N's content, or (an undo of an insert) node N taken back out.
        if let Some((n, _)) = tags::extract_src(old_inner) {
            let Some(book) = self.file.as_mut() else {
                return false;
            };
            if taken_out {
                return book.doc.delete(n).is_some() && self.save();
            }
            return match book.doc.replace(n, text) {
                Ok(true) => self.save(),
                Ok(false) => true,
                Err(_) => false,
            };
        }
        // A new node: at `<srcins=M>` (Ctrl+I, Ctrl+A), or after the last one
        // for the `i` placeholder of an empty level.
        let level = self.inner.clone();
        let Some(book) = &self.file else {
            return false;
        };
        let pos = match tags::extract_src_insert(old_inner) {
            Some(m) => book.doc.srcins_position(&level, m),
            None if old_inner.is_empty() && !text.is_empty() => {
                book.doc.node_at(&level).map(|p| p.children.len())
            }
            None => None,
        };
        let Some(pos) = pos else {
            return false;
        };
        self.insert_node(level, pos, Node::new(text))
    }

    // ---- Editing a folder -------------------------------------------------------

    /// A new spreadsheet in the folder the list is in, or a folder for a name
    /// ending in `:`. Never over anything that is there.
    fn create(&mut self, typed: &str) -> bool {
        if let Some(folder) = typed.trim().strip_suffix(':') {
            let folder = folder.trim();
            if folder.is_empty() || folder.contains(['/', '\\']) {
                return false;
            }
            return match std::fs::create_dir(self.dir.join(folder)) {
                Ok(()) => {
                    self.refresh = true;
                    true
                }
                Err(e) => self.fail(
                    "spreadsheet-error-create",
                    &[("file", folder.to_owned()), ("err", e.to_string())],
                ),
            };
        }
        let Some(name) = files::new_file_name(typed) else {
            return false;
        };
        let path = self.dir.join(&name);
        let root = Book::new_tree(&t("spreadsheet-sheet-default", &[]));
        let written = ff::encode(&root)
            .map_err(|e| std::io::Error::other(format!("{e:?}")))
            .and_then(|bytes| {
                let mut f = std::fs::File::create_new(&path)?;
                std::io::Write::write_all(&mut f, &bytes)
            });
        match written {
            Ok(()) => {
                self.refresh = true;
                true
            }
            Err(e) => self.fail(
                "spreadsheet-error-create",
                &[("file", name), ("err", e.to_string())],
            ),
        }
    }

    /// The entry a folder row names: the name as it is when that is there,
    /// else with its tags and escapes taken off.
    fn entry_name(&self, row: &str) -> String {
        let inner = tags::extract_input(row).unwrap_or_else(|| row.to_owned());
        if !inner.is_empty() && std::fs::symlink_metadata(self.dir.join(&inner)).is_ok() {
            return inner;
        }
        tags::strip_display(&inner)
    }

    fn rename(&mut self, old_row: &str, new_name: &str) -> bool {
        let old = self.entry_name(old_row);
        let new_name = new_name.trim();
        if old.is_empty() || new_name.is_empty() || old == new_name {
            return false;
        }
        if new_name.contains(['/', '\\']) {
            return false;
        }
        match std::fs::rename(self.dir.join(&old), self.dir.join(new_name)) {
            Ok(()) => {
                self.refresh = true;
                true
            }
            Err(e) => self.fail(
                "spreadsheet-error-rename",
                &[
                    ("old", old),
                    ("new", new_name.to_owned()),
                    ("err", e.to_string()),
                ],
            ),
        }
    }

    /// Ctrl+D in a folder: the file or folder to the trash, after a snapshot
    /// so an undo can bring it back even from an emptied trash.
    fn trash(&mut self, row: &str) -> bool {
        let name = self.entry_name(row);
        if name.is_empty() {
            return false;
        }
        let full = self.dir.join(&name);
        let side_effect = fs_snapshot::snapshot_for_delete(&full);
        if let Err(err) = self.desktop.trash(&full) {
            return self.fail("spreadsheet-error-trash", &[("file", name), ("err", err)]);
        }
        let payload = FfonElement::new_str(B64.encode(fs_snapshot::encode(&side_effect)));
        self.timeline.push(ProviderOp {
            command: OP_TRASH.to_owned(),
            payload: sicompass_sdk::plugin::encode_one(&payload),
            label: t("spreadsheet-op-trash", &[("file", name)]),
        });
        self.refresh = true;
        true
    }

    // ---- Undo ---------------------------------------------------------------

    /// Queue an insert or delete of `node` at `pos` under `parent` in the file
    /// at `file`, the subtree in the payload so both directions can be
    /// replayed.
    fn record_node(
        &mut self,
        command: &str,
        file: &Path,
        parent: &[usize],
        pos: usize,
        node: &Node,
        label: &str,
    ) {
        let Ok(bytes) = ff::encode(node) else {
            return;
        };
        let parent: Vec<String> = parent.iter().map(usize::to_string).collect();
        let text = format!(
            "{}\n{};{pos};{}",
            file.display(),
            parent.join("."),
            B64.encode(bytes)
        );
        self.timeline.push(ProviderOp {
            command: command.to_owned(),
            payload: sicompass_sdk::plugin::encode_one(&FfonElement::new_str(text)),
            label: t(label, &[]),
        });
    }

    /// Apply a recorded node op one way or the other: `put` puts the node back
    /// in, otherwise it is taken out. The file is the one recorded, whether or
    /// not the list is in it.
    fn replay(&mut self, entry: &ProviderOp, put: bool) -> Result<(), String> {
        let Some(payload) = sicompass_sdk::plugin::decode_one(&entry.payload) else {
            return Ok(());
        };
        let Some((file, parent, pos, node)) = payload.as_str().and_then(decode_op) else {
            return Ok(());
        };
        let open_here = self.file.as_ref().is_some_and(|b| b.path == file);
        let mut other;
        let book = if open_here {
            self.file.as_mut().unwrap()
        } else {
            other = Book::open(&file).map_err(|e| e.to_string())?;
            &mut other
        };
        let done = if put {
            book.doc.insert(&parent, pos, node).is_ok()
        } else {
            book.doc.remove(&parent, pos).is_some()
        };
        if !done {
            return Ok(());
        }
        book.changed();
        book.save().map_err(|e| {
            t(
                "spreadsheet-error-save",
                &[("file", file_name(&file)), ("err", e.to_string())],
            )
        })?;
        self.refresh = true;
        Ok(())
    }

    fn untrash(&mut self, entry: &ProviderOp) -> Result<(), String> {
        let Some(side_effect) = decode_snapshot(entry) else {
            return Ok(());
        };
        let desktop = &self.desktop;
        fs_snapshot::restore(&side_effect, |p| desktop.restore(p))
            .map_err(|err| t("spreadsheet-error-undo", &[("err", err)]))?;
        self.refresh = true;
        Ok(())
    }

    fn retrash(&mut self, entry: &ProviderOp) -> Result<(), String> {
        let path = match decode_snapshot(entry) {
            Some(
                FsSideEffect::TrashedFile { original_path, .. }
                | FsSideEffect::TrashedDir { original_path, .. },
            ) => original_path,
            Some(FsSideEffect::RenameOnly { from, .. }) => from,
            _ => return Ok(()),
        };
        self.desktop
            .trash(&path)
            .map_err(|err| t("spreadsheet-error-undo", &[("err", err)]))?;
        self.refresh = true;
        Ok(())
    }

    // ---- Comments -----------------------------------------------------------

    /// The node path of the cell a row names, if the row is a cell's: a node
    /// three levels down, under a sheet and a column.
    fn cell_of_row(&self, elem_key: &str) -> Option<Vec<usize>> {
        let book = self.file.as_ref()?;
        let inner = tags::extract_input(elem_key)?;
        let (n, _) = tags::extract_src(&inner)?;
        let path = book.doc.path_of(n)?;
        (path.len() == 3).then_some(path)
    }

    fn add_comment(&mut self, elem_key: &str) {
        let Some(cell) = self.cell_of_row(elem_key) else {
            self.fail("spreadsheet-error-no-cell", &[]);
            return;
        };
        if !self.writable() {
            return;
        }
        let has_one = self
            .file
            .as_ref()
            .and_then(|b| b.doc.node_at(&cell))
            .is_some_and(|c| !c.children.is_empty());
        if has_one {
            self.fail("spreadsheet-error-has-comment", &[]);
            return;
        }
        let Some(book) = self.file.as_mut() else {
            return;
        };
        let file = book.path.clone();
        let node = Node::new("");
        if book.doc.insert(&cell, 0, node.clone()).is_err() || !self.save() {
            return;
        }
        self.record_node(
            OP_INSERT,
            &file,
            &cell,
            0,
            &node,
            "spreadsheet-op-add-comment",
        );
        // Into the comment, so `i` writes it. Every level inside a file
        // starts with its meta row.
        if let Some(mut to) = self.indices_to(&file) {
            to.extend(cell.iter().map(|&i| i as u32 + 1));
            to.push(1);
            self.navigation = Some(NavigationRequest::SelectPath(to));
        }
        self.say(t("spreadsheet-say-comment-added", &[]));
    }

    fn remove_comment(&mut self, elem_key: &str) {
        let Some(cell) = self.cell_of_row(elem_key) else {
            self.fail("spreadsheet-error-no-cell", &[]);
            return;
        };
        if !self.writable() {
            return;
        }
        let Some(book) = self.file.as_mut() else {
            return;
        };
        let file = book.path.clone();
        let Some(node) = book.doc.remove(&cell, 0) else {
            self.fail("spreadsheet-error-no-comment", &[]);
            return;
        };
        if !self.save() {
            return;
        }
        self.record_node(
            OP_DELETE,
            &file,
            &cell,
            0,
            &node,
            "spreadsheet-op-remove-comment",
        );
        self.say(t("spreadsheet-say-comment-removed", &[]));
    }

    fn save_as_ff(&mut self, elem_key: &str) {
        // In an office file, that file. In a folder, the file on the row.
        let loaded;
        let book = match &self.file {
            Some(book) => book,
            None => {
                let name = self.entry_name(elem_key);
                let path = self.dir.join(&name);
                if !files::is_office(&name) || !path.is_file() {
                    self.fail("spreadsheet-error-not-office", &[]);
                    return;
                }
                match Book::open(&path) {
                    Ok(b) => {
                        loaded = b;
                        &loaded
                    }
                    Err(err) => {
                        self.fail("spreadsheet-error-open", &[("file", name), ("err", err)]);
                        return;
                    }
                }
            }
        };
        if !book.read_only {
            self.fail("spreadsheet-error-not-office", &[]);
            return;
        }
        let target = book.ff_path();
        match book.save_as_ff() {
            Ok(path) => {
                self.refresh = true;
                self.say(t("spreadsheet-say-saved-as", &[("file", file_name(&path))]));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                self.fail("spreadsheet-error-exists", &[("file", file_name(&target))]);
            }
            Err(e) => {
                self.fail(
                    "spreadsheet-error-save",
                    &[("file", file_name(&target)), ("err", e.to_string())],
                );
            }
        }
    }

    // ---- Where things are in the list -----------------------------------------

    /// The list rows, level by level from the plugin's top, that lead to
    /// `file`: a folder's position in its parent's listing, then the file's.
    fn indices_to(&self, file: &Path) -> Option<Vec<u32>> {
        let rel = file.strip_prefix(&self.root).ok()?;
        let mut dir = self.root.clone();
        let mut out = Vec::new();
        for part in rel.components() {
            let name = part.as_os_str().to_string_lossy();
            let entries = files::list(&dir).ok()?;
            let pos = entries.iter().position(|e| e.name == name)?;
            out.push(pos as u32);
            dir.push(&*name);
        }
        Some(out)
    }

    // ---- The grid ---------------------------------------------------------------

    fn say_cell(&mut self) {
        let Some(g) = &self.grid else { return };
        let Some(s) = g.book.sheet(g.sheet) else {
            return;
        };
        let at = g.cursor;
        let raw = sheet::raw(s, at);
        let value = g.book.values(g.sheet).get(at).to_string();
        let mut text = if raw.is_empty() {
            t("spreadsheet-say-empty", &[("address", at.to_string())])
        } else {
            t(
                "spreadsheet-say-cell",
                &[("address", at.to_string()), ("value", value)],
            )
        };
        if raw.starts_with('=') {
            text.push_str(", ");
            text.push_str(&t(
                "spreadsheet-say-formula",
                &[("formula", raw.to_owned())],
            ));
        }
        if let Some(comment) = sheet::comment(s, at) {
            text.push_str(", ");
            text.push_str(&t(
                "spreadsheet-say-comment",
                &[("comment", comment.to_owned())],
            ));
        }
        self.say(text);
    }

    fn move_to(&mut self, col: usize, row: usize) -> bool {
        let Some(g) = self.grid.as_mut() else {
            return false;
        };
        g.cursor = CellRef::new(
            col.min(formula::MAX_COLS - 1),
            row.min(formula::MAX_ROWS - 1),
        );
        self.say_cell();
        true
    }

    fn move_by(&mut self, dc: isize, dr: isize) -> bool {
        let Some(g) = &self.grid else { return false };
        let col = g.cursor.col.saturating_add_signed(dc);
        let row = g.cursor.row.saturating_add_signed(dr);
        self.move_to(col, row)
    }

    /// Leave the grid. `make` (Enter) first adds empty columns and cells up to
    /// the cursor, so the list has a row to land on, and only in a file that
    /// may be written. Otherwise (Escape, or a read-only file) the list lands
    /// on the nearest cell there is.
    fn leave_grid(&mut self, make: bool) {
        let Some(g) = self.grid.as_mut() else {
            self.dashboard_request = Some(DashboardRequest::Leave);
            return;
        };
        let (sheet_at, mut col, row) = (g.sheet, g.cursor.col, g.cursor.row);
        if make
            && !g.book.read_only
            && let Some(s) = g.book.doc.root.children.get_mut(sheet_at)
        {
            let mut grew = false;
            while s.children.len() <= col {
                let i = s.children.len();
                s.children
                    .push(Node::branch(format!("{}:", column_name(i)), vec![]));
                grew = true;
            }
            let column = &mut s.children[col];
            while column.children.len() <= row {
                column.children.push(Node::new(""));
                grew = true;
            }
            if grew {
                g.book.doc.root.rehash();
                g.book.changed();
                if let Err(e) = g.book.save() {
                    let file = file_name(&g.book.path);
                    self.error = Some(t(
                        "spreadsheet-error-save",
                        &[("file", file), ("err", e.to_string())],
                    ));
                }
            }
        }
        let Some(g) = &self.grid else { return };
        // The nearest cell there is. Every level inside a file starts with its
        // meta row, so a node's row is its position plus one.
        let sheet_node = g.book.sheet(sheet_at);
        let cols = sheet_node.map_or(0, |s| s.children.len());
        let mut tail = vec![sheet_at as u32 + 1];
        if cols > 0 {
            col = col.min(cols - 1);
            tail.push(col as u32 + 1);
            let cells = sheet_node.map_or(0, |s| s.children[col].children.len());
            if cells > 0 {
                tail.push(row.min(cells - 1) as u32 + 1);
            }
        }
        let file = g.book.path.clone();
        // The list may be in this very file: read it again, so it has what
        // the grid added.
        if self.file.as_ref().is_some_and(|b| b.path == file)
            && let Ok(fresh) = Book::open(&file)
        {
            self.file = Some(fresh);
        }
        if let Some(mut to) = self.indices_to(&file) {
            to.extend(tail);
            self.navigation = Some(NavigationRequest::SelectPath(to));
        }
        self.refresh = true;
        self.dashboard_request = Some(DashboardRequest::Leave);
    }

    fn grid_key(&mut self, key: Key) -> bool {
        use Keysym as K;
        let page = self.page_rows.max(1) as isize;
        match key.sym {
            K::Left | K::Ch('h') if !key.ctrl => self.move_by(-1, 0),
            K::Right | K::Ch('l') if !key.ctrl => self.move_by(1, 0),
            K::Up | K::Ch('k') if !key.ctrl => self.move_by(0, -1),
            K::Down | K::Ch('j') if !key.ctrl => self.move_by(0, 1),
            K::PageUp => self.move_by(0, -page),
            K::PageDown => self.move_by(0, page),
            K::Home if key.ctrl => self.move_to(0, 0),
            K::Home => {
                let row = self.grid.as_ref().map_or(0, |g| g.cursor.row);
                self.move_to(0, row)
            }
            K::End => {
                let Some(g) = &self.grid else { return false };
                let (cols, rows) = g.book.sheet(g.sheet).map_or((0, 0), sheet::size);
                let last_col = cols.saturating_sub(1);
                if key.ctrl {
                    self.move_to(last_col, rows.saturating_sub(1))
                } else {
                    let row = g.cursor.row;
                    self.move_to(last_col, row)
                }
            }
            K::Enter => {
                self.leave_grid(true);
                true
            }
            K::Escape => {
                self.leave_grid(false);
                true
            }
            _ => false,
        }
    }
}

/// `path`'s file name, for messages.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// A message in the user's language.
fn t(key: &str, args: &[(&str, String)]) -> String {
    let mut a = localize::Args::new();
    for (k, v) in args {
        a.set(k, v.clone());
    }
    localize::t_args(key, &a)
}

/// A node op's payload: the file, then the parent's path (child positions
/// joined by `.`), the position, and the subtree as base64 `.ff` bytes.
fn decode_op(text: &str) -> Option<(PathBuf, Vec<usize>, usize, Node)> {
    let (file, rest) = text.split_once('\n')?;
    let mut parts = rest.splitn(3, ';');
    let path = parts.next()?;
    let parent = if path.is_empty() {
        Vec::new()
    } else {
        path.split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<Vec<usize>>>()?
    };
    let pos = parts.next()?.parse().ok()?;
    let node = ff::decode(&B64.decode(parts.next()?).ok()?).ok()?;
    Some((PathBuf::from(file), parent, pos, node))
}

/// A trash op's snapshot.
fn decode_snapshot(entry: &ProviderOp) -> Option<FsSideEffect> {
    let payload = sicompass_sdk::plugin::decode_one(&entry.payload)?;
    let bytes = B64.decode(payload.as_str()?).ok()?;
    fs_snapshot::decode(&bytes)
}

/// Whether this user may write to `path`, a folder (`dir`) or a file, asked
/// the way the text editor asks.
#[cfg(unix)]
fn may_write(path: &Path, dir: bool) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let mode = if dir {
        libc::W_OK | libc::X_OK
    } else {
        libc::W_OK
    };
    // SAFETY: a valid C string, which `access` only reads.
    if unsafe { libc::access(c.as_ptr(), mode) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
fn may_write(_path: &Path, _dir: bool) -> std::io::Result<()> {
    Ok(())
}

fn home_dir() -> Option<PathBuf> {
    std::env::home_dir()
}

// ---------------------------------------------------------------------------
// The plugin
// ---------------------------------------------------------------------------

impl Plugin for Spreadsheet {
    fn new() -> Self {
        Spreadsheet::new_at(
            files::resolve_folder("", home_dir().as_deref()),
            Box::new(HostDesktop),
        )
    }

    fn describe(&self) -> Descriptor {
        Descriptor {
            name: "spreadsheet".to_owned(),
            display_name: t("spreadsheet-display-name", &[]),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            stable_root_key: true,
            // The text editor's way of editing a `.ff` tree: `<src=N>` rows,
            // `<srcins=M>` inserts, `commit_edit` and `delete_item`.
            has_editor_semantics: true,
            path_is_filesystem: true,
            dashboard_kind: DashboardKind::Interactive,
            ..Default::default()
        }
    }

    fn init(&mut self) {
        book::set_unsupported_comment(t(
            "spreadsheet-unsupported-formula",
            &[("formula", "{}".to_owned())],
        ));
        let setting = sicompass_sdk::plugin::host::get_setting("spreadsheetPath");
        let root = files::resolve_folder(setting.as_deref().unwrap_or(""), home_dir().as_deref());
        self.set_root(root);
    }

    fn on_setting_change(&mut self, key: &str, value: &str) {
        if key == "spreadsheetPath" {
            let root = files::resolve_folder(value, home_dir().as_deref());
            if root != self.root {
                self.set_root(root);
                self.refresh = true;
            }
        }
    }

    fn poll(&mut self) -> PollResult {
        let needs_refresh = std::mem::take(&mut self.refresh);
        PollResult {
            at_root: self.at_root(),
            needs_refresh,
            error: self.error.take(),
            announcement: self.announcement.take(),
            dashboard_request: self.dashboard_request.take(),
            navigation_request: self.navigation.take(),
            structural_edit_here: true,
            dashboard_here: true,
            ..Default::default()
        }
    }

    fn fetch(&mut self) -> Vec<FfonElement> {
        if self.file.is_some() {
            return self.file_rows(&self.inner);
        }
        match Self::folder_rows(&self.dir) {
            Ok(rows) => rows,
            Err(e) => {
                self.fail(
                    "spreadsheet-folder-missing",
                    &[
                        ("path", self.dir.display().to_string()),
                        ("err", e.to_string()),
                    ],
                );
                Vec::new()
            }
        }
    }

    fn push_path(&mut self, segment: &str) {
        if self.file.is_some() {
            self.inner = self.child_path(segment);
        } else {
            // Right sends the inside of the row's `<input>`, and the app's
            // own walks send a real name. A name that is there is taken at
            // its word.
            let name = self.entry_name(segment);
            let candidate = self.dir.join(&name);
            if candidate.is_dir() {
                self.dir = candidate;
            } else if candidate.is_file() && files::is_spreadsheet(&name) {
                self.open_file(&candidate);
            }
        }
        self.sync_path_str();
    }

    fn pop_path(&mut self) {
        if !self.inner.is_empty() {
            self.inner.pop();
        } else if self.file.is_some() {
            self.file = None;
        } else if self.dir != self.root {
            self.dir.pop();
        }
        self.sync_path_str();
    }

    fn current_path(&self) -> &str {
        &self.path_str
    }

    /// A path [`Spreadsheet::current_path`] rendered: a folder under the
    /// spreadsheet path or a file in one, then `@N` for each child position
    /// inside the file. Anything outside the spreadsheet path (`/`, which the
    /// app sends for the top) is the top.
    fn set_current_path(&mut self, path: &str) {
        self.dir = self.root.clone();
        self.file = None;
        self.inner.clear();
        let rel = Path::new(path)
            .strip_prefix(&self.root)
            .map(Path::to_owned)
            .unwrap_or_default();
        for part in rel.components() {
            let part = part.as_os_str().to_string_lossy();
            let part = part.as_ref();
            if self.file.is_some() {
                self.inner = self.child_path(part);
                continue;
            }
            let next = self.dir.join(part);
            if next.is_dir() {
                self.dir = next;
            } else if next.is_file() && files::is_spreadsheet(part) {
                self.open_file(&next);
            } else {
                break;
            }
        }
        self.sync_path_str();
    }

    /// The row the list was on when it came to the current path, as the level
    /// above renders it: how a restored tab, which walks the `@N` path, knows
    /// which row each step was.
    fn fetch_subtree_parent_key(&mut self) -> Option<String> {
        let (rows, pos) = match (&self.file, self.inner.split_last()) {
            // Inside a file every level starts with its meta row.
            (Some(_), Some((&last, parent))) => {
                let row = if last == META { 0 } else { last + 1 };
                (self.file_rows(parent), row)
            }
            (Some(book), None) => {
                let name = file_name(&book.path);
                let pos = files::list(&self.dir)
                    .ok()?
                    .iter()
                    .position(|e| e.name == name)?;
                (Self::folder_rows(&self.dir).ok()?, pos)
            }
            (None, _) if self.dir != self.root => {
                let parent = self.dir.parent()?.to_owned();
                let name = file_name(&self.dir);
                let pos = files::list(&parent)
                    .ok()?
                    .iter()
                    .position(|e| e.name == name)?;
                (Self::folder_rows(&parent).ok()?, pos)
            }
            (None, _) => return None,
        };
        rows.get(pos).map(|row| match row {
            FfonElement::Str(s) => s.clone(),
            FfonElement::Obj(o) => o.key.clone(),
        })
    }

    fn commit_edit(&mut self, old: &str, new: &str) -> bool {
        let old_inner = tags::extract_input(old).unwrap_or_else(|| old.to_owned());
        // The app sends what was typed as it was typed. Only an undo or redo
        // replays whole rows, as both `old` and `new`.
        let replayed = tags::extract_input(old).and_then(|_| tags::extract_input(new));
        let text = match &replayed {
            Some(inner) => tags::strip_display(inner),
            None => new.to_owned(),
        };
        if self.file.is_some() {
            let taken_out = replayed
                .as_deref()
                .and_then(tags::extract_src_insert)
                .is_some();
            return self.edit_file(&old_inner, &text, taken_out);
        }
        // A folder: a new row is a new spreadsheet (or a folder, for a name
        // ending in `:`), an edited one a rename.
        if old_inner.is_empty() {
            return !text.trim().is_empty() && self.create(&text);
        }
        self.rename(&old_inner, &text)
    }

    fn create_file(&mut self, name: &str) -> bool {
        self.file.is_none() && self.create(name)
    }

    fn create_directory(&mut self, name: &str) -> bool {
        self.file.is_none() && self.create(&format!("{name}:"))
    }

    fn delete_item(&mut self, name: &str) -> bool {
        if self.file.is_none() {
            return self.trash(name);
        }
        if !self.writable() {
            return false;
        }
        let inner = tags::extract_input(name).unwrap_or_else(|| name.to_owned());
        let Some((n, _)) = tags::extract_src(&inner) else {
            return false;
        };
        let Some(book) = self.file.as_mut() else {
            return false;
        };
        let file = book.path.clone();
        let Some((parent, pos, node)) = book.doc.delete(n) else {
            return false;
        };
        if !self.save() {
            return false;
        }
        self.record_node(
            OP_DELETE,
            &file,
            &parent,
            pos,
            &node,
            "spreadsheet-op-delete",
        );
        true
    }

    /// Why nothing can be added or changed here: an office file is only read,
    /// and a folder or file the user may not write to says so before anything
    /// is typed.
    fn cannot_add_here(&mut self) -> Option<String> {
        match &self.file {
            Some(book) if book.read_only => Some(t(
                "spreadsheet-error-read-only",
                &[("file", file_name(&book.path))],
            )),
            Some(book) => {
                let err = may_write(&book.path, false).err()?;
                Some(t(
                    "spreadsheet-error-change-here",
                    &[("file", file_name(&book.path)), ("err", err.to_string())],
                ))
            }
            None => {
                let err = may_write(&self.dir, true).err()?;
                Some(t(
                    "spreadsheet-error-add-here",
                    &[
                        ("path", self.dir.display().to_string()),
                        ("err", err.to_string()),
                    ],
                ))
            }
        }
    }

    fn take_timeline_entries(&mut self) -> Vec<ProviderOp> {
        std::mem::take(&mut self.timeline)
    }

    fn undo(&mut self, entry: &ProviderOp) -> Result<(), String> {
        match entry.command.as_str() {
            OP_INSERT => self.replay(entry, false),
            OP_DELETE => self.replay(entry, true),
            OP_TRASH => self.untrash(entry),
            _ => Ok(()),
        }
    }

    fn redo(&mut self, entry: &ProviderOp) -> Result<(), String> {
        match entry.command.as_str() {
            OP_INSERT => self.replay(entry, true),
            OP_DELETE => self.replay(entry, false),
            OP_TRASH => self.retrash(entry),
            _ => Ok(()),
        }
    }

    fn commands(&self) -> Vec<String> {
        if self.grid.is_some() {
            return Vec::new();
        }
        vec![
            CMD_ADD_COMMENT.to_owned(),
            CMD_REMOVE_COMMENT.to_owned(),
            CMD_SAVE_AS_FF.to_owned(),
        ]
    }

    fn command_label(&self, cmd: &str) -> String {
        match cmd {
            CMD_ADD_COMMENT => t("spreadsheet-cmd-add-comment", &[]),
            CMD_REMOVE_COMMENT => t("spreadsheet-cmd-remove-comment", &[]),
            CMD_SAVE_AS_FF => t("spreadsheet-cmd-save-as-ff", &[]),
            other => other.to_owned(),
        }
    }

    /// Always `None`: each command acts at once and says what it did.
    fn handle_command(
        &mut self,
        cmd: &str,
        elem_key: &str,
        _elem_type: i32,
    ) -> Result<Option<FfonElement>, String> {
        match cmd {
            CMD_ADD_COMMENT => self.add_comment(elem_key),
            CMD_REMOVE_COMMENT => self.remove_comment(elem_key),
            CMD_SAVE_AS_FF => self.save_as_ff(elem_key),
            _ => {}
        }
        Ok(None)
    }

    // ---- The grid ---------------------------------------------------------------

    fn set_dashboard_palette(&mut self, palette: Palette) {
        self.palette = palette;
    }

    fn set_dashboard_entry(&mut self, path: &[u32]) {
        self.entry_path = path.iter().map(|&i| i as usize).collect();
    }

    /// Open the grid on what the list cursor is on: in a file, its sheet and
    /// cell. In a folder, a spreadsheet's first sheet at A1.
    fn enter_dashboard(&mut self) {
        let entry = std::mem::take(&mut self.entry_path);
        // How many of the entry's indices are folders below the top.
        let depth = self
            .dir
            .strip_prefix(&self.root)
            .map_or(0, |rel| rel.components().count());
        let (book, rest) = match &self.file {
            // Inside the file every level starts with its meta row, so a
            // node's position is its row minus one (a meta counts as the
            // first node).
            // The open file, not read again: an office file took as long to
            // read as it did to open.
            Some(open) => (
                Some(open.copy()),
                entry
                    .get(depth + 1..)
                    .unwrap_or(&[])
                    .iter()
                    .map(|i| i.saturating_sub(1))
                    .collect(),
            ),
            None => {
                let on = entry.get(depth).copied();
                let name = files::list(&self.dir)
                    .ok()
                    .and_then(|e| on.and_then(|i| e.into_iter().nth(i)))
                    .filter(|e| !e.is_dir)
                    .map(|e| e.name);
                (
                    name.and_then(|n| Book::open(&self.dir.join(n)).ok()),
                    Vec::new(),
                )
            }
        };
        let Some(book) = book else {
            self.say(t("spreadsheet-say-no-file", &[]));
            self.dashboard_request = Some(DashboardRequest::Leave);
            return;
        };
        let sheets = book.doc.root.children.len().max(1);
        let sheet = rest.first().copied().unwrap_or(0).min(sheets - 1);
        let cursor = CellRef::new(
            rest.get(1).copied().unwrap_or(0),
            rest.get(2).copied().unwrap_or(0),
        );
        self.grid = Some(Grid {
            book,
            sheet,
            cursor,
            layout: Layout::default(),
            rows: 0,
        });
        let name = self
            .grid
            .as_ref()
            .and_then(|g| g.book.sheet(g.sheet))
            .map(|s| sheet::name(s).to_owned())
            .unwrap_or_default();
        self.say_cell();
        let cell = self.announcement.take().unwrap_or_default();
        self.say(t(
            "spreadsheet-say-grid",
            &[("sheet", name), ("cell", cell)],
        ));
    }

    fn leave_dashboard(&mut self) {
        self.grid = None;
        self.refresh = true;
    }

    fn dashboard_render(&mut self, cols: u16, rows: u16) -> Frame {
        let comment_label = t("spreadsheet-grid-comment", &[]);
        let read_only_label = t("spreadsheet-grid-read-only", &[]);
        let palette = self.palette;
        let Some(g) = self.grid.as_mut() else {
            return sicompass_sdk::plugin::blank_frame(cols, rows);
        };
        g.layout = Layout::fit(cols, rows, g.cursor, g.layout.left, g.layout.top);
        g.rows = rows;
        self.page_rows = g.layout.rows;
        let empty = Node::new("");
        let sheet_node = g.book.sheet(g.sheet).unwrap_or(&empty);
        let values = g.book.values(g.sheet);
        render::render(
            &render::View {
                sheet: sheet_node,
                values: &values,
                cursor: g.cursor,
                layout: g.layout,
                palette,
                comment_label: &comment_label,
                read_only_label: g.book.read_only.then_some(read_only_label.as_str()),
            },
            cols,
            rows,
        )
    }

    fn dashboard_rules(&mut self) -> Vec<Rule> {
        self.grid
            .as_ref()
            .map(|g| render::rules(&g.layout, &self.palette, g.rows))
            .unwrap_or_default()
    }

    fn dashboard_key(&mut self, key: Key) -> bool {
        self.grid_key(key)
    }

    fn dashboard_mouse(&mut self, mouse: Mouse) -> bool {
        let Some(g) = &self.grid else { return false };
        match mouse.kind {
            MouseKind::Press if mouse.button == Some(MouseButton::Left) => {
                match g.layout.cell_at(mouse.col, mouse.row) {
                    Some(at) => self.move_to(at.col, at.row),
                    None => false,
                }
            }
            MouseKind::WheelUp => self.move_by(0, -3),
            MouseKind::WheelDown => self.move_by(0, 3),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
