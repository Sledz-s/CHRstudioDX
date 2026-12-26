use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use image::{ImageBuffer, Rgba};
use rfd::FileDialog;

use crate::document::BinaryDocument;
use crate::i18n::{I18n, load_saved_language, save_language};
use crate::formats::{custom_format, TileFormat, TileLayout, FORMATS};
use crate::nes::inspect_ines;
use crate::operations::{flood_fill, rasterize_shape, remap_pixel_ids, rotate_clockwise, rotate_counterclockwise, ShapeKind};
use crate::palettes::{all_palette_names, build_banks, PRESET_NAMES};
use crate::palette_io::{encode_chrpal, parse_palette_file, PaletteFile};
use crate::selection::{group_shape, selection_origin, DisplayMode};

const TILE_COLUMNS: usize = 16;
const MAX_FILE_SIZE: usize = 256 * 1024 * 1024;
const PREVIEW_ZOOM: f32 = 3.0;

pub struct ChrApp {
    document: BinaryDocument,
    tabs: Vec<Option<TabState>>,
    active_tab: usize,
    format: TileFormat,
    chr_rom_range: Option<(usize, usize)>,
    data_view: DataView,
    offset: usize,
    offset_input: String,
    display_mode: DisplayMode,
    selection_size: usize,
    selected_tile: usize,
    editor_zoom: usize,
    preview_zoom: f32,
    paint_index: usize,
    editor_tool: EditorTool,
    shape_drag: Option<ShapeDrag>,
    clipboard: Option<TileClipboard>,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    text_input_focused: bool,
    i18n: I18n,
    startup_placeholder: bool,

    preset_name: String,
    palette_banks: Vec<Vec<Color32>>,
    palette_overrides: HashMap<String, Vec<Vec<Color32>>>,
    /// Full imported RGB table (up to 256 colors), separate from the active pixel-ID banks.
    source_palette_colors: Vec<Color32>,
    source_palette_overrides: HashMap<String, Vec<Color32>>,
    imported_palette_names: Vec<String>,
    active_bank: usize,
    palette_remap: Option<PaletteRemapDialog>,

    recent_files: Vec<PathBuf>,
    status: String,
    error_message: Option<String>,

    show_new_dialog: bool,
    new_size_input: String,
    new_fill_input: String,
    show_resize_dialog: bool,
    resize_size_input: String,
    resize_fill_input: String,
    pending_resize_target: Option<usize>,
    show_custom_dialog: bool,
    custom_bpp: usize,
    custom_layout: TileLayout,
    show_discard_dialog: bool,
    pending_action: Option<PendingAction>,

    overview_rect: Rect,
    editor_rect: Rect,
}

#[derive(Clone)]
enum PendingAction {
    CloseActiveTab,
}

/// Which part of a recognized NES cartridge file is currently shown as tiles.
/// The underlying document always remains the complete original file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DataView {
    WholeRom,
    ChrRom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditorTool {
    Pencil,
    Fill,
    Line,
    Rectangle,
    Ellipse,
}

impl EditorTool {
    fn shape_kind(self) -> Option<ShapeKind> {
        match self {
            Self::Line => Some(ShapeKind::Line),
            Self::Rectangle => Some(ShapeKind::Rectangle),
            Self::Ellipse => Some(ShapeKind::Ellipse),
            Self::Pencil | Self::Fill => None,
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Pencil => "tools.pencil",
            Self::Fill => "tools.fill",
            Self::Line => "tools.line",
            Self::Rectangle => "tools.rectangle",
            Self::Ellipse => "tools.ellipse",
        }
    }
}

struct ShapeDrag {
    start: (usize, usize),
    end: (usize, usize),
    value: u8,
    tool: ShapeKind,
}

struct TabState {
    document: BinaryDocument,
    format: TileFormat,
    chr_rom_range: Option<(usize, usize)>,
    data_view: DataView,
    offset: usize,
    offset_input: String,
    display_mode: DisplayMode,
    selection_size: usize,
    selected_tile: usize,
    editor_zoom: usize,
    clipboard: Option<TileClipboard>,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    startup_placeholder: bool,
}

impl TabState {
    fn new(document: BinaryDocument) -> Self {
        Self {
            document,
            format: FORMATS[1],
            chr_rom_range: None,
            data_view: DataView::WholeRom,
            offset: 0,
            offset_input: "0x00000000".into(),
            display_mode: DisplayMode::Tile8x8,
            selection_size: 1,
            selected_tile: 0,
            editor_zoom: 16,
            clipboard: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            startup_placeholder: false,
        }
    }


}

#[derive(Clone)]
struct TileClipboard {
    width_tiles: usize,
    height_tiles: usize,
    pixels: Vec<u8>,
}

/// Live state for the original-vs-remapped palette comparison window.
struct PaletteRemapDialog {
    tab_index: usize,
    selected_tile: usize,
    offset: usize,
    format: TileFormat,
    chr_rom_range: Option<(usize, usize)>,
    data_view: DataView,
    width: usize,
    height: usize,
    original_pixels: Vec<u8>,
    /// Maps each source pixel ID to its destination pixel ID.
    mapping: Vec<u8>,
}

#[derive(Clone)]
struct ByteChange {
    offset: usize,
    before: u8,
    after: u8,
}

#[derive(Clone)]
struct UndoEntry {
    changes: Vec<ByteChange>,
}

const MAX_UNDO_STEPS: usize = 128;

impl ChrApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let format = FORMATS[1];
        let preset_name = "Grayscale".to_string();
        let palette_banks = build_banks(&preset_name, format.color_count());
        let recent_files = load_recent_files();
        let i18n = I18n::load(load_saved_language(&config_dir()));
        let mut app = Self {
            document: BinaryDocument::new_workspace(),
            tabs: Vec::new(),
            active_tab: 0,
            format,
            chr_rom_range: None,
            data_view: DataView::WholeRom,
            offset: 0,
            offset_input: "0x00000000".into(),
            display_mode: DisplayMode::Tile8x8,
            selection_size: 1,
            selected_tile: 0,
            editor_zoom: 16,
            preview_zoom: PREVIEW_ZOOM,
            paint_index: 1,
            editor_tool: EditorTool::Pencil,
            shape_drag: None,
            clipboard: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            text_input_focused: false,
            i18n,
            startup_placeholder: true,
            preset_name,
            palette_banks,
            palette_overrides: HashMap::new(),
            source_palette_colors: Vec::new(),
            source_palette_overrides: HashMap::new(),
            imported_palette_names: Vec::new(),
            active_bank: 0,
            palette_remap: None,
            recent_files,
            status: "".into(),
            error_message: None,
            show_new_dialog: false,
            new_size_input: "8192".into(),
            new_fill_input: "00".into(),
            show_resize_dialog: false,
            resize_size_input: "8192".into(),
            resize_fill_input: "00".into(),
            pending_resize_target: None,
            show_custom_dialog: false,
            custom_bpp: 2,
            custom_layout: TileLayout::Sequential,
            show_discard_dialog: false,
            pending_action: None,
            overview_rect: Rect::NOTHING,
            editor_rect: Rect::NOTHING,
        };
        let initial_status = app.tr("status.initial");
        app.status = initial_status;
        app.store_active_tab();
        app.update_title(_cc.egui_ctx.clone());
        app
    }

    fn take_active_tab_state(&mut self) -> TabState {
        TabState {
            document: std::mem::replace(&mut self.document, BinaryDocument::new_workspace()),
            format: self.format,
            chr_rom_range: self.chr_rom_range,
            data_view: self.data_view,
            offset: std::mem::replace(&mut self.offset, 0),
            offset_input: std::mem::replace(&mut self.offset_input, "0x00000000".into()),
            display_mode: self.display_mode,
            selection_size: std::mem::replace(&mut self.selection_size, 1),
            selected_tile: std::mem::replace(&mut self.selected_tile, 0),
            editor_zoom: std::mem::replace(&mut self.editor_zoom, 16),
            clipboard: self.clipboard.take(),
            undo_stack: std::mem::take(&mut self.undo_stack),
            redo_stack: std::mem::take(&mut self.redo_stack),
            startup_placeholder: std::mem::replace(&mut self.startup_placeholder, false),
        }
    }

    fn store_active_tab(&mut self) {
        let state = self.take_active_tab_state();
        if self.active_tab < self.tabs.len() {
            self.tabs[self.active_tab] = Some(state);
        } else {
            self.tabs.push(Some(state));
            self.active_tab = self.tabs.len() - 1;
        }
        // Keep a live working copy in the app fields. The stored tab owns the
        // previous buffers only until it is activated again, avoiding copies
        // of potentially large ROM files when switching tabs.
        if let Some(state) = self.tabs[self.active_tab].take() {
            self.restore_tab_state(state);
        }
    }

    fn restore_tab_state(&mut self, state: TabState) {
        self.document = state.document;
        self.format = state.format;
        self.ensure_palette_capacity(state.format.color_count());
        self.chr_rom_range = state.chr_rom_range;
        self.data_view = state.data_view;
        self.offset = state.offset;
        self.offset_input = state.offset_input;
        self.display_mode = state.display_mode;
        self.selection_size = state.selection_size;
        self.selected_tile = state.selected_tile;
        self.editor_zoom = state.editor_zoom;
        self.clipboard = state.clipboard;
        self.undo_stack = state.undo_stack;
        self.redo_stack = state.redo_stack;
        self.startup_placeholder = state.startup_placeholder;
        self.clamp_selection();
    }

    fn activate_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active_tab {
            return;
        }
        let current = self.take_active_tab_state();
        self.tabs[self.active_tab] = Some(current);
        if let Some(next) = self.tabs[index].take() {
            self.active_tab = index;
            self.restore_tab_state(next);
            self.shape_drag = None;
            self.set_status(self.tr("status.tab_switched"));
        }
    }

    fn add_tab_state(&mut self, state: TabState) {
        let current = self.take_active_tab_state();
        let replace_pristine_startup = is_pristine_startup_placeholder(&current);

        if self.active_tab < self.tabs.len() {
            if replace_pristine_startup {
                // The initial blank workspace is only a placeholder. Replace it
                // when the user opens/creates a real document without editing it.
                self.tabs[self.active_tab] = Some(state);
            } else {
                self.tabs[self.active_tab] = Some(current);
                self.tabs.push(Some(state));
                self.active_tab = self.tabs.len() - 1;
            }
        } else {
            self.tabs.push(Some(state));
            self.active_tab = self.tabs.len() - 1;
        }

        if let Some(next) = self.tabs[self.active_tab].take() {
            self.restore_tab_state(next);
        }
        self.shape_drag = None;
    }

    fn create_workspace_tab(&mut self, size: usize, fill: u8) {
        let mut document = BinaryDocument::new_workspace();
        document.create(size, fill);
        let state = TabState::new(document);
        self.add_tab_state(state);
        self.set_status(self.trf("status.new_tab", &[("size", format_size(size))]));
    }

    fn request_close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if index != self.active_tab {
            self.activate_tab(index);
        }
        if self.document.dirty {
            self.pending_action = Some(PendingAction::CloseActiveTab);
            self.show_discard_dialog = true;
        } else {
            self.close_active_tab();
        }
    }

    fn close_active_tab(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        self.tabs.remove(self.active_tab);
        if self.tabs.is_empty() {
            self.active_tab = 0;
            let state = TabState::new(BinaryDocument::new_workspace());
            self.tabs.push(Some(state));
        } else {
            self.active_tab = self.active_tab.min(self.tabs.len() - 1);
        }
        if let Some(state) = self.tabs[self.active_tab].take() {
            self.restore_tab_state(state);
        }
        self.shape_drag = None;
        self.set_status(self.tr("status.tab_closed"));
    }

    /// Returns the active byte range. The document itself always contains the
    /// complete file; CHR-ROM mode only changes which bytes are displayed.
    fn data_bounds(&self) -> (usize, usize) {
        let file_len = self.document.data.len();
        match self.data_view {
            DataView::WholeRom => (0, file_len),
            DataView::ChrRom => match self.chr_rom_range {
                Some((start, end)) => {
                    let start = start.min(file_len);
                    (start, end.min(file_len).max(start))
                }
                None => (0, 0),
            },
        }
    }

    fn has_chr_rom(&self) -> bool {
        self.chr_rom_range.is_some_and(|(start, end)| end > start && start < self.document.data.len())
    }

    fn tile_count(&self) -> usize {
        let (start, end) = self.data_bounds();
        let offset = self.offset.clamp(start, end);
        end.saturating_sub(offset) / self.format.bytes_per_tile()
    }

    fn group_shape(&self) -> (usize, usize) {
        group_shape(self.display_mode, self.selection_size)
    }

    /// Odczytuje zaznaczony prostokąt jako jedną tablicę indeksów kolorów.
    fn read_selection_pixels(&self) -> (usize, usize, Vec<u8>) {
        let (tiles_w, tiles_h) = self.group_shape();
        let width = tiles_w * 8;
        let height = tiles_h * 8;
        let mut pixels = vec![0; width * height];
        let count = self.tile_count();
        let origin_x = self.selected_tile % TILE_COLUMNS;
        let origin_y = self.selected_tile / TILE_COLUMNS;

        for tile_y in 0..tiles_h {
            for tile_x in 0..tiles_w {
                let tile_index = (origin_y + tile_y) * TILE_COLUMNS + origin_x + tile_x;
                if tile_index >= count { continue; }
                let byte_offset = self.offset + tile_index * self.format.bytes_per_tile();
                let tile = self.format.decode(&self.document.data, byte_offset);
                for y in 0..8 {
                    let destination = (tile_y * 8 + y) * width + tile_x * 8;
                    pixels[destination..destination + 8].copy_from_slice(&tile[y]);
                }
            }
        }
        (tiles_w, tiles_h, pixels)
    }

    fn capture_tile_bytes(&self, tile_index: usize) -> Vec<(usize, u8)> {
        let byte_offset = self.offset + tile_index * self.format.bytes_per_tile();
        let end = byte_offset.saturating_add(self.format.bytes_per_tile()).min(self.document.data.len());
        (byte_offset..end)
            .map(|offset| (offset, self.document.data[offset]))
            .collect()
    }

    fn commit_history(&mut self, before: Vec<(usize, u8)>) {
        let changes: Vec<ByteChange> = before
            .into_iter()
            .filter_map(|(offset, old)| {
                let new = *self.document.data.get(offset)?;
                (old != new).then_some(ByteChange { offset, before: old, after: new })
            })
            .collect();

        if changes.is_empty() {
            return;
        }

        self.undo_stack.push(UndoEntry { changes });
        if self.undo_stack.len() > MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        let Some(entry) = self.undo_stack.pop() else {
            self.set_status(self.tr("status.no_undo"));
            return;
        };
        for change in &entry.changes {
            if let Some(byte) = self.document.data.get_mut(change.offset) {
                *byte = change.before;
            }
        }
        self.document.dirty = true;
        self.redo_stack.push(entry);
        self.set_status(self.tr("status.undo"));
    }

    fn redo(&mut self) {
        let Some(entry) = self.redo_stack.pop() else {
            self.set_status(self.tr("status.no_redo"));
            return;
        };
        for change in &entry.changes {
            if let Some(byte) = self.document.data.get_mut(change.offset) {
                *byte = change.after;
            }
        }
        self.document.dirty = true;
        self.undo_stack.push(entry);
        self.set_status(self.tr("status.redo"));
    }

    /// Zapisuje prostokąt pikseli od lewego górnego kafelka zaznaczenia.
    /// Wymiary mogą być mniejsze od zaznaczenia, np. przy wklejaniu.
    fn write_pixel_patch(&mut self, width: usize, height: usize, pixels: &[u8]) -> usize {
        if width == 0 || height == 0 || pixels.len() != width.saturating_mul(height) {
            return 0;
        }
        let count = self.tile_count();
        let origin_x = self.selected_tile % TILE_COLUMNS;
        let origin_y = self.selected_tile / TILE_COLUMNS;
        let mut changed = 0;
        let tiles_w = width.div_ceil(8);
        let tiles_h = height.div_ceil(8);
        let mut before = Vec::new();
        for tile_y in 0..tiles_h {
            for tile_x in 0..tiles_w {
                let tile_index = (origin_y + tile_y) * TILE_COLUMNS + origin_x + tile_x;
                if tile_index < count {
                    before.extend(self.capture_tile_bytes(tile_index));
                }
            }
        }

        for y in 0..height {
            for x in 0..width {
                let tile_x = x / 8;
                let tile_y = y / 8;
                let tile_index = (origin_y + tile_y) * TILE_COLUMNS + origin_x + tile_x;
                if tile_index >= count { continue; }
                let byte_offset = self.offset + tile_index * self.format.bytes_per_tile();
                let value = pixels[y * width + x];
                if !self.format.set_pixel(&mut self.document.data, byte_offset, x % 8, y % 8, value).is_empty() {
                    changed += 1;
                }
            }
        }
        if changed > 0 {
            self.document.dirty = true;
            self.commit_history(before);
        }
        changed
    }

    fn copy_selection(&mut self) {
        let (width_tiles, height_tiles, pixels) = self.read_selection_pixels();
        self.clipboard = Some(TileClipboard { width_tiles, height_tiles, pixels });
        self.set_status(self.trf("status.copy", &[("width", width_tiles.to_string()), ("height", height_tiles.to_string())]));
    }

    fn cut_selection(&mut self) {
        let (width_tiles, height_tiles, mut pixels) = self.read_selection_pixels();
        self.clipboard = Some(TileClipboard {
            width_tiles,
            height_tiles,
            pixels: pixels.clone(),
        });
        pixels.fill(0);
        let changed = self.write_pixel_patch(width_tiles * 8, height_tiles * 8, &pixels);
        self.set_status(self.trf("status.cut", &[("width", width_tiles.to_string()), ("height", height_tiles.to_string()), ("count", changed.to_string())]));
    }

    fn paste_selection(&mut self) {
        let Some(clipboard) = self.clipboard.clone() else {
            self.set_status(self.tr("status.clipboard_empty"));
            return;
        };
        let (target_w, target_h) = self.group_shape();
        let width_tiles = clipboard.width_tiles.min(target_w);
        let height_tiles = clipboard.height_tiles.min(target_h);
        let source_width = clipboard.width_tiles * 8;
        let width = width_tiles * 8;
        let height = height_tiles * 8;
        let mut patch = vec![0; width * height];
        for y in 0..height {
            let src = y * source_width;
            let dst = y * width;
            patch[dst..dst + width].copy_from_slice(&clipboard.pixels[src..src + width]);
        }
        let changed = self.write_pixel_patch(width, height, &patch);
        self.set_status(self.trf("status.paste", &[("width", width_tiles.to_string()), ("height", height_tiles.to_string()), ("count", changed.to_string())]));
    }

    fn rotate_selection(&mut self, clockwise: bool) {
        let (width_tiles, height_tiles, pixels) = self.read_selection_pixels();
        if width_tiles != height_tiles {
            self.set_status(self.tr("status.rotate_square"));
            return;
        }
        let side = width_tiles * 8;
        let rotated = if clockwise {
            rotate_clockwise(&pixels, side, side)
        } else {
            rotate_counterclockwise(&pixels, side, side)
        };
        if let Some(rotated) = rotated {
            let changed = self.write_pixel_patch(side, side, &rotated);
            self.set_status(self.trf("status.rotated", &[("direction", self.tr(if clockwise { "rotation.right" } else { "rotation.left" })), ("count", changed.to_string())]));
        }
    }

    fn fill_selection(&mut self, start_x: usize, start_y: usize, replacement: u8) {
        let (width_tiles, height_tiles, mut pixels) = self.read_selection_pixels();
        let width = width_tiles * 8;
        let height = height_tiles * 8;
        let changed = flood_fill(&mut pixels, width, height, start_x, start_y, replacement);
        if changed > 0 {
            self.write_pixel_patch(width, height, &pixels);
        }
        self.set_status(self.trf("status.filled", &[("count", changed.to_string()), ("color", replacement.to_string())]));
    }

    fn apply_shape(&mut self, drag: ShapeDrag) {
        let (width_tiles, height_tiles, mut pixels) = self.read_selection_pixels();
        let width = width_tiles * 8;
        let height = height_tiles * 8;
        let points = rasterize_shape(drag.tool, width, height, drag.start, drag.end);
        for (x, y) in &points {
            pixels[*y * width + *x] = drag.value;
        }
        let changed = self.write_pixel_patch(width, height, &pixels);
        self.set_status(self.trf("status.shape", &[("count", changed.to_string()), ("tool", self.tr(match drag.tool { ShapeKind::Line => "tools.line", ShapeKind::Rectangle => "tools.rectangle", ShapeKind::Ellipse => "tools.ellipse" }))]));
    }

    fn toggle_tool(&mut self) {
        self.editor_tool = if self.editor_tool == EditorTool::Fill {
            EditorTool::Pencil
        } else {
            EditorTool::Fill
        };
        self.shape_drag = None;
        let key = match self.editor_tool {
            EditorTool::Pencil => "status.tool_pencil",
            EditorTool::Fill => "status.tool_fill",
            _ => "status.tool_changed",
        };
        self.set_status(self.tr(key));
    }

    fn clamp_selection(&mut self) {
        let (w, h) = self.group_shape();
        self.selected_tile = selection_origin(self.selected_tile, self.tile_count(), w, h, TILE_COLUMNS);
    }

    fn set_offset(&mut self, offset: usize) {
        // Offsets are absolute file offsets, even while viewing only CHR-ROM.
        let (start, end) = self.data_bounds();
        self.offset = offset.clamp(start, end);
        self.offset_input = format!("0x{:08X}", self.offset);
        self.clamp_selection();
    }

    fn step_offset(&mut self, amount: isize) {
        let (start, end) = self.data_bounds();
        let next = if amount < 0 {
            self.offset.saturating_sub(amount.unsigned_abs()).max(start)
        } else {
            self.offset.saturating_add(amount as usize).min(end)
        };
        self.set_offset(next);
    }

    fn set_data_view(&mut self, view: DataView) {
        match view {
            DataView::WholeRom => {
                self.data_view = DataView::WholeRom;
                self.set_offset(0);
                self.selected_tile = 0;
                self.set_status(self.tr("status.whole_rom"));
            }
            DataView::ChrRom => {
                if let Some((start, end)) = self.chr_rom_range.filter(|(start, end)| {
                    end > start && *start < self.document.data.len()
                }) {
                    self.data_view = DataView::ChrRom;
                    self.set_offset(start);
                    self.selected_tile = 0;
                    self.set_status(self.trf("status.chr_view", &[("start", format!("{start:08X}")), ("end", format!("{end:08X}"))]));
                } else {
                    self.set_status(self.tr("status.chr_unavailable"));
                }
            }
        }
        self.clamp_selection();
    }

    fn refresh_view_after_resize(&mut self) -> bool {
        let switched_to_rom = self.data_view == DataView::ChrRom && !self.has_chr_rom();
        if switched_to_rom {
            self.data_view = DataView::WholeRom;
            self.offset = 0;
            self.offset_input = "0x00000000".into();
            self.selected_tile = 0;
        } else {
            self.set_offset(self.offset);
        }
        self.clamp_selection();
        switched_to_rom
    }

    fn set_format(&mut self, format: TileFormat) {
        self.format = format;
        self.ensure_palette_capacity(format.color_count());
        self.clamp_selection();
    }

    fn set_selection_size(&mut self, value: usize) {
        self.selection_size = value.clamp(1, 4);
        self.clamp_selection();
    }

    fn update_title(&self, ctx: egui::Context) {
        let name = self.document.path.as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| self.tr("tabs.untitled"));
        let dirty = if self.document.dirty { " *" } else { "" };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("CHRstudioDX — {name}{dirty}")));
    }

    fn tr(&self, key: &str) -> String {
        self.i18n.text(key)
    }

    fn trf(&self, key: &str, values: &[(&str, String)]) -> String {
        let mut text = self.tr(key);
        for (name, value) in values {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    fn format_label(&self, format: TileFormat) -> String {
        match format.key {
            "1bpp" => self.tr("format.one_bit"),
            "nes" => self.tr("format.nes"),
            "gb" => self.tr("format.game_boy"),
            "snes2" => self.tr("format.snes_2bpp"),
            "snes4" => self.tr("format.snes_4bpp"),
            "snes8" => self.tr("format.snes_8bpp"),
            "custom" => {
                let layout_key = match format.layout {
                    TileLayout::Sequential => "format.sequential",
                    TileLayout::Interleaved => "format.interleaved",
                    TileLayout::Paired => "format.paired",
                };
                self.trf("format.custom_planar", &[
                    ("bpp", format.bpp.to_string()),
                    ("layout", self.tr(layout_key)),
                ])
            }
            _ => format.name.to_string(),
        }
    }

    fn display_mode_label(&self, mode: DisplayMode) -> String {
        match mode {
            DisplayMode::Tile8x8 => self.tr("display.tile_8x8"),
            DisplayMode::Sprite8x16 => self.tr("display.sprite_8x16"),
            DisplayMode::Block16x16 => self.tr("display.block_16x16"),
        }
    }

    fn palette_preset_label(&self, name: &str) -> String {
        let key = match name {
            "Grayscale" => "palette.preset.grayscale",
            "NES - Classic" => "palette.preset.nes_classic",
            "NES - Famicom" => "palette.preset.nes_famicom",
            "NES - Pastel" => "palette.preset.nes_pastel",
            "NES - Night" => "palette.preset.nes_night",
            "Game Boy DMG" => "palette.preset.game_boy_dmg",
            "Game Boy Pocket" => "palette.preset.game_boy_pocket",
            "Amber CRT" => "palette.preset.amber_crt",
            "Terminal Green" => "palette.preset.terminal_green",
            "CGA Cyan/Magenta" => "palette.preset.cga",
            "PICO-8" => "palette.preset.pico8",
            "Sweetie 16" => "palette.preset.sweetie16",
            "DawnBringer 16" => "palette.preset.dawnbringer16",
            _ => return name.to_string(),
        };
        self.tr(key)
    }

    fn set_language(&mut self, code: &str) {
        if self.i18n.set_language(code) {
            save_language(&config_dir(), code);
            let language_name = self.i18n.languages().into_iter()
                .find(|(candidate, _)| candidate == code)
                .map(|(_, name)| name)
                .unwrap_or_else(|| code.to_string());
            let status = format!("{}: {}", self.tr("menu.language"), language_name);
            self.set_status(status);
        }
    }

    fn localize_error(&self, error: String) -> String {
        const OPEN_PREFIX: &str = "Nie udało się otworzyć pliku: ";
        const SAVE_PREFIX: &str = "Nie udało się zapisać pliku: ";
        const PNG_PREFIX: &str = "Nie udało się wyeksportować PNG: ";
        const LOAD_PALETTE_PREFIX: &str = "Nie udało się odczytać palety: ";
        const SAVE_PALETTE_PREFIX: &str = "Nie udało się zapisać palety: ";

        if let Some(detail) = error.strip_prefix(OPEN_PREFIX) {
            return self.trf("error.open_file", &[("error", detail.to_string())]);
        }
        if let Some(detail) = error.strip_prefix(SAVE_PREFIX) {
            return self.trf("error.save_file", &[("error", detail.to_string())]);
        }
        if let Some(detail) = error.strip_prefix(PNG_PREFIX) {
            return self.trf("error.export_png", &[("error", detail.to_string())]);
        }
        if let Some(detail) = error.strip_prefix(LOAD_PALETTE_PREFIX) {
            return self.trf("error.load_palette", &[("error", detail.to_string())]);
        }
        if let Some(detail) = error.strip_prefix(SAVE_PALETTE_PREFIX) {
            return self.trf("error.save_palette", &[("error", detail.to_string())]);
        }
        if error == "Archiwa ZIP nie są obsługiwane. Otwórz surowy plik ROM, CHR, BIN lub inny plik binarny." {
            return self.tr("error.zip_open_extension");
        }
        if error == "To archiwum ZIP. CHRstudioDX otwiera surowe dane binarne, a nie archiwa ZIP." {
            return self.tr("error.zip_open_signature");
        }
        if error == "CHRstudioDX zapisuje surowe dane binarne, nie archiwa ZIP. Wybierz inne rozszerzenie." {
            return self.tr("error.zip_save");
        }
        if error == "Najpierw wybierz Save As." {
            return self.tr("error.save_as_first");
        }
        self.localize_palette_parse_error(error)
    }

    fn localize_palette_parse_error(&self, error: String) -> String {
        if let Some(rest) = error.strip_prefix("Nieznana sekcja palety: [") {
            if let Some((section, _)) = rest.split_once("].") {
                return self.trf("error.palette_unknown_section", &[("section", section.to_string())]);
            }
        }
        if let Some(rest) = error.strip_prefix("Nieprawidłowa sekcja banku: [") {
            if let Some((section, _)) = rest.split_once("].") {
                return self.trf("error.palette_invalid_section", &[("section", section.to_string())]);
            }
        }
        if let Some(rest) = error.strip_prefix("Bank ") {
            if let Some((bank, _)) = rest.split_once(" zawiera więcej niż 256 kolorów.") {
                return self.trf("error.palette_bank_too_many", &[("bank", bank.to_string())]);
            }
        }
        if let Some(detail) = error.strip_prefix("Nieprawidłowy kolor w pliku palety: ") {
            return self.trf("error.palette_invalid_color", &[("value", detail.to_string())]);
        }
        if let Some(detail) = error.strip_prefix("Nie rozpoznaję wiersza palety: ") {
            return self.trf("error.palette_unknown_line", &[("value", detail.to_string())]);
        }
        if let Some(rest) = error.strip_prefix("Nieprawidłowy kolor RGB w wierszu ") {
            return self.trf("error.palette_jasc_color_line", &[("line", rest.trim_end_matches('.').to_string())]);
        }
        if let Some(rest) = error.strip_prefix("Wiersz ") {
            if let Some(line) = rest.strip_suffix(" musi zawierać trzy wartości RGB.") {
                return self.trf("error.palette_jasc_triplet", &[("line", line.to_string())]);
            }
        }

        let key = match error.as_str() {
            "Plik CHRstudioDX może zawierać od 1 do 4 banków palety." => Some("error.palette_bank_count"),
            "Plik palety nie zawiera żadnych kolorów." => Some("error.palette_empty"),
            "W pliku znaleziono pusty bank palety. Każdy zadeklarowany bank musi zawierać kolor." => Some("error.palette_empty_bank"),
            "Nieprawidłowy nagłówek JASC-PAL. Oczekiwano wersji 0100." => Some("error.palette_jasc_header"),
            "Nieprawidłowa liczba kolorów w JASC-PAL." => Some("error.palette_jasc_count"),
            "JASC-PAL musi zawierać od 1 do 256 kompletnych kolorów RGB." => Some("error.palette_jasc_range"),
            "Nieznany format palety. Obsługiwane są .chrpal, JASC-PAL, RGB24 (3 bajty na kolor), NES 64×RGB (.pal, 192 B) i SNES BGR555 (.pal, 512 B)." => Some("error.palette_unknown_format"),
            "Surowa paleta RGB może zawierać maksymalnie 256 kolorów." => Some("error.palette_raw_limit"),
            _ => None,
        };
        key.map(|key| self.tr(key)).unwrap_or(error)
    }

    fn set_status(&mut self, text: impl Into<String>) {
        self.status = text.into();
    }

    fn request_new(&mut self) {
        self.show_new_dialog = true;
    }

    fn request_open(&mut self, path: PathBuf) {
        let resolved = path.canonicalize().unwrap_or_else(|_| path.clone());
        if self.document.path.as_ref().is_some_and(|open| {
            open.canonicalize().unwrap_or_else(|_| open.clone()) == resolved
        }) {
            self.set_status(self.tr("status.file_already_open"));
            return;
        }

        for index in 0..self.tabs.len() {
            if index == self.active_tab { continue; }
            let is_same_file = self.tabs[index].as_ref()
                .and_then(|tab| tab.document.path.as_ref())
                .is_some_and(|open| open.canonicalize().unwrap_or_else(|_| open.clone()) == resolved);
            if is_same_file {
                self.activate_tab(index);
                return;
            }
        }

        self.load_file(&path);
    }

    fn open_dialog(&mut self) {
        // No extension filter: raw binary files can have any name or suffix.
        // ZIP archives are rejected by BinaryDocument::load.
        if let Some(path) = FileDialog::new().pick_file() {
            self.request_open(path);
        }
    }

    fn load_file(&mut self, path: &Path) {
        let mut document = BinaryDocument::new_workspace();
        match document.load(path) {
            Ok(()) => {
                let suffix = path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
                let mut state = TabState::new(document);
                if suffix == "gb" || suffix == "gbc" { state.format = FORMATS[2]; }
                if suffix == "sfc" || suffix == "smc" { state.format = FORMATS[4]; }
                if suffix == "chr" || suffix == "nes" { state.format = FORMATS[1]; }

                let mut message = self.trf("status.opened_binary", &[("path", path.display().to_string())]);
                if let Some(info) = inspect_ines(&state.document.data) {
                    state.format = FORMATS[1];
                    state.chr_rom_range = info.chr_rom_range();
                    if let Some((start, end)) = state.chr_rom_range {
                        state.data_view = DataView::ChrRom;
                        state.offset = start;
                        state.offset_input = format!("0x{:08X}", state.offset);
                        message = self.trf("status.opened_nes", &[
                            ("format", if info.nes2 { "NES 2.0" } else { "iNES" }.to_string()),
                            ("mapper", info.mapper.to_string()),
                            ("prg", format_size(info.prg_size)),
                            ("chr", format_size(info.chr_size)),
                        ]);
                        debug_assert!(end > start);
                    } else if info.chr_ram {
                        message = self.tr("status.chr_ram");
                    } else {
                        message = self.tr("status.chr_incomplete");
                    }
                }

                self.add_tab_state(state);
                self.add_recent(path);
                self.set_status(message);
            }
            Err(error) => self.error_message = Some(self.localize_error(error)),
        }
    }

    fn save_file(&mut self) {
        if self.document.path.is_none() {
            self.save_file_as();
            return;
        }
        match self.document.save() {
            Ok(()) => {
                if let Some(path) = self.document.path.clone() { self.add_recent(&path); }
                self.set_status(self.tr("status.saved"));
            }
            Err(error) => self.error_message = Some(self.localize_error(error)),
        }
    }

    fn save_file_as(&mut self) {
        let mut dialog = FileDialog::new();
        if let Some(path) = &self.document.path {
            if let Some(parent) = path.parent() { dialog = dialog.set_directory(parent); }
            if let Some(name) = path.file_name() { dialog = dialog.set_file_name(name.to_string_lossy().to_string()); }
        }
        if let Some(path) = dialog.save_file() {
            match self.document.save_as(&path) {
                Ok(()) => {
                    self.add_recent(&path);
                    self.startup_placeholder = false;
                    self.set_status(self.trf("status.saved_as", &[("path", path.display().to_string())]));
                }
                Err(error) => self.error_message = Some(self.localize_error(error)),
            }
        }
    }

    fn export_png(&mut self) {
        let filter_name = self.tr("filter.png");
        let Some(path) = FileDialog::new().add_filter(&filter_name, &["png"]).save_file() else { return; };
        let count = self.tile_count();
        let rows = count.div_ceil(TILE_COLUMNS);
        if count == 0 || rows == 0 {
            self.error_message = Some(self.tr("error.no_tiles"));
            return;
        }
        let width = TILE_COLUMNS * 8;
        let height = rows * 8;
        if width.saturating_mul(height) > 100_000_000 {
            self.error_message = Some(self.tr("error.png_too_large"));
            return;
        }
        let mut image = ImageBuffer::<Rgba<u8>, Vec<u8>>::new(width as u32, height as u32);
        for tile_index in 0..count {
            let tx = tile_index % TILE_COLUMNS;
            let ty = tile_index / TILE_COLUMNS;
            let pixels = self.format.decode(&self.document.data, self.offset + tile_index * self.format.bytes_per_tile());
            for y in 0..8 {
                for x in 0..8 {
                    let color_index = pixels[y][x] as usize;
                    let color = self.palette_banks[self.active_bank][color_index.min(self.palette_banks[self.active_bank].len() - 1)];
                    let [r, g, b, a] = color.to_srgba_unmultiplied();
                    image.put_pixel((tx * 8 + x) as u32, (ty * 8 + y) as u32, Rgba([r, g, b, a]));
                }
            }
        }
        match image.save(&path) {
            Ok(()) => self.set_status(self.trf("status.exported_png", &[("path", path.display().to_string())])),
            Err(error) => self.error_message = Some(self.localize_error(format!("Nie udało się wyeksportować PNG: {error}"))),
        }
    }

    fn add_recent(&mut self, path: &Path) {
        let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.recent_files.retain(|p| p != &resolved);
        self.recent_files.insert(0, resolved);
        self.recent_files.truncate(3);
        store_recent_files(&self.recent_files);
    }

    fn jump_to_chr(&mut self) {
        if self.chr_rom_range.is_some() {
            self.set_data_view(DataView::ChrRom);
        } else if inspect_ines(&self.document.data).is_some_and(|info| info.chr_ram) {
            self.set_status(self.tr("status.chr_ram"));
        } else {
            self.set_status(self.tr("status.chr_incomplete"));
        }
    }

    fn ensure_palette_capacity(&mut self, color_count: usize) {
        let defaults = build_banks(&self.preset_name, color_count);
        for (bank_index, bank) in self.palette_banks.iter_mut().enumerate() {
            let old_len = bank.len();
            if old_len < color_count {
                bank.resize(color_count, Color32::WHITE);
                for index in old_len..color_count {
                    bank[index] = defaults[bank_index][index];
                }
            }
        }
        self.paint_index = self.paint_index.min(color_count.saturating_sub(1));
    }

    fn change_preset(&mut self, new_name: &str) {
        if self.preset_name == new_name { return; }
        self.palette_overrides.insert(self.preset_name.clone(), self.palette_banks.clone());
        self.source_palette_overrides.insert(self.preset_name.clone(), self.source_palette_colors.clone());
        self.preset_name = new_name.to_string();
        let target_len = self.palette_banks.iter().map(|bank| bank.len()).max().unwrap_or(4).max(self.format.color_count());
        let defaults = build_banks(new_name, target_len);
        self.palette_banks = self.palette_overrides.get(new_name).cloned().unwrap_or_else(|| defaults.clone());
        self.source_palette_colors = self.source_palette_overrides.get(new_name).cloned().unwrap_or_default();
        for (bank_index, bank) in self.palette_banks.iter_mut().enumerate() {
            let old_len = bank.len();
            if old_len < target_len {
                bank.resize(target_len, Color32::WHITE);
                for index in old_len..target_len {
                    bank[index] = defaults[bank_index][index];
                }
            }
        }
        self.active_bank = 0;
        self.paint_index = self.paint_index.min(self.format.color_count() - 1);
    }

    fn change_bank(&mut self, bank: usize) {
        self.active_bank = bank.min(3);
        self.paint_index = self.paint_index.min(self.format.color_count() - 1);
    }

    fn import_palette(&mut self) {
        let filter_name = self.tr("filter.palette");
        let Some(path) = FileDialog::new()
            .add_filter(&filter_name, &["chrpal", "pal", "txt"])
            .pick_file()
        else { return; };

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error_message = Some(self.localize_error(format!("Nie udało się odczytać palety: {error}")));
                return;
            }
        };
        let imported_name = self.tr("palette.imported_name");
        let fallback = path.file_stem().and_then(|value| value.to_str()).unwrap_or(&imported_name);
        match parse_palette_file(&bytes, fallback) {
            Ok(palette) => self.install_imported_palette(palette),
            Err(error) => self.error_message = Some(self.localize_error(error)),
        }
    }

    fn install_imported_palette(&mut self, palette: PaletteFile) {
        let mut name = palette.name.trim().to_string();
        if name.is_empty() { name = self.tr("palette.imported_name"); }
        let built_in_or_user = all_palette_names().iter().any(|existing| *existing == name.as_str());
        if built_in_or_user || self.imported_palette_names.iter().any(|existing| existing == &name) {
            let base = name.clone();
            let mut suffix = 2usize;
            while all_palette_names().iter().any(|existing| *existing == name.as_str())
                || self.imported_palette_names.iter().any(|existing| existing == &name)
            {
                name = format!("{base} ({suffix})");
                suffix += 1;
            }
        }

        let requested_count = palette.banks.iter().map(Vec::len).max().unwrap_or(4)
            .max(self.format.color_count()).clamp(1, 256);
        let defaults = build_banks("Grayscale", requested_count);
        let first_bank = palette.banks.first().cloned().unwrap_or_default();
        let mut banks = Vec::with_capacity(4);
        for bank_index in 0..4 {
            let source = palette.banks.get(bank_index).unwrap_or(&first_bank);
            let mut colors: Vec<Color32> = source.iter().take(requested_count)
                .map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
                .collect();
            while colors.len() < requested_count {
                colors.push(defaults[bank_index][colors.len()]);
            }
            banks.push(colors);
        }

        self.preset_name = name.clone();
        self.palette_banks = banks.clone();
        self.palette_overrides.insert(name.clone(), banks);
        self.source_palette_colors = palette.banks.first().cloned().unwrap_or_default()
            .into_iter().map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2])).collect();
        self.source_palette_overrides.insert(name.clone(), self.source_palette_colors.clone());
        self.imported_palette_names.push(name.clone());
        self.active_bank = 0;
        self.paint_index = self.paint_index.min(self.format.color_count().saturating_sub(1));
        self.set_status(self.trf("status.palette_loaded", &[("name", name), ("count", palette.banks.len().to_string())]));
    }

    fn export_palette(&mut self) {
        let filter_name = self.tr("filter.chrpal");
        let Some(path) = FileDialog::new()
            .add_filter(&filter_name, &["chrpal"])
            .set_file_name(format!("{}.chrpal", safe_file_stem(&self.preset_name)))
            .save_file()
        else { return; };

        let banks = self.palette_banks.iter().take(4).map(|bank| {
            bank.iter().map(|color| {
                let [red, green, blue, _] = color.to_srgba_unmultiplied();
                [red, green, blue]
            }).collect::<Vec<_>>()
        }).collect();
        let palette = PaletteFile { name: self.preset_name.clone(), banks };
        let encoded = encode_chrpal(&palette);
        match fs::write(&path, encoded) {
            Ok(()) => self.set_status(self.trf("status.palette_saved", &[("path", path.display().to_string())])),
            Err(error) => self.error_message = Some(self.localize_error(format!("Nie udało się zapisać palety: {error}"))),
        }
    }

    fn open_palette_remap(&mut self) {
        let (width_tiles, height_tiles, original_pixels) = self.read_selection_pixels();
        if original_pixels.is_empty() || width_tiles == 0 || height_tiles == 0 {
            self.set_status(self.tr("status.no_remap"));
            return;
        }
        let color_count = self.format.color_count();
        self.palette_remap = Some(PaletteRemapDialog {
            tab_index: self.active_tab,
            selected_tile: self.selected_tile,
            offset: self.offset,
            format: self.format,
            chr_rom_range: self.chr_rom_range,
            data_view: self.data_view,
            width: width_tiles * 8,
            height: height_tiles * 8,
            original_pixels,
            mapping: (0..color_count).map(|index| index as u8).collect(),
        });
    }

    fn apply_palette_remap(&mut self, remap: PaletteRemapDialog) {
        if remap.tab_index != self.active_tab {
            self.set_status(self.tr("status.remap_tab_changed"));
            return;
        }
        let remapped = remap_pixel_ids(&remap.original_pixels, &remap.mapping);
        // Apply to the same selection and byte region that were previewed, even
        // if the non-modal compare window allowed the user to click elsewhere.
        let previous = (self.selected_tile, self.offset, self.format, self.chr_rom_range, self.data_view);
        self.selected_tile = remap.selected_tile;
        self.offset = remap.offset;
        self.format = remap.format;
        self.chr_rom_range = remap.chr_rom_range;
        self.data_view = remap.data_view;
        let changed = self.write_pixel_patch(remap.width, remap.height, &remapped);
        (self.selected_tile, self.offset, self.format, self.chr_rom_range, self.data_view) = previous;
        self.offset_input = format!("0x{:08X}", self.offset);
        self.set_status(self.trf("status.remap_applied", &[("count", changed.to_string())]));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Handle shortcuts after widgets have been laid out. This lets us
        // distinguish a focused text field from the drawing canvas/menu,
        // instead of relying on egui_wants_keyboard_input() which can be true
        // while the application still expects global editor shortcuts.
        let text_focused = self.text_input_focused;
        let (ctrl, alt, shift, plus, equals, minus, zero, keys, arrows, key_n, key_o, key_s,
             key_x, key_c, key_v, key_z, key_y, key_r, key_g, key_b, key_l, key_u, key_e, key_w, key_tab) = ctx.input(|i| {
            (
                i.modifiers.ctrl,
                i.modifiers.alt,
                i.modifiers.shift,
                i.key_pressed(egui::Key::Plus),
                i.key_pressed(egui::Key::Equals),
                i.key_pressed(egui::Key::Minus),
                i.key_pressed(egui::Key::Num0),
                [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4].map(|k| i.key_pressed(k)),
                [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown].map(|k| i.key_pressed(k)),
                i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::O),
                i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::X),
                i.key_pressed(egui::Key::C),
                i.key_pressed(egui::Key::V),
                i.key_pressed(egui::Key::Z),
                i.key_pressed(egui::Key::Y),
                i.key_pressed(egui::Key::R),
                i.key_pressed(egui::Key::G),
                i.key_pressed(egui::Key::B),
                i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::U),
                i.key_pressed(egui::Key::E),
                i.key_pressed(egui::Key::W),
                i.key_pressed(egui::Key::Tab),
            )
        });

        if ctrl && !text_focused {
            if plus || (equals && shift) { self.editor_zoom = (self.editor_zoom + 2).min(64); }
            if minus { self.editor_zoom = self.editor_zoom.saturating_sub(2).max(2); }
            if zero { self.editor_zoom = 16; }
            if key_n { self.request_new(); }
            if key_o { self.open_dialog(); }
            if key_s { self.save_file(); }
            if key_w { self.request_close_tab(self.active_tab); }
            if key_tab && self.tabs.len() > 1 {
                let next = if shift {
                    (self.active_tab + self.tabs.len() - 1) % self.tabs.len()
                } else {
                    (self.active_tab + 1) % self.tabs.len()
                };
                self.activate_tab(next);
            }
            if key_x { self.cut_selection(); }
            if key_c { self.copy_selection(); }
            if key_v { self.paste_selection(); }
            if key_z {
                if shift { self.redo(); } else { self.undo(); }
            }
            if key_y { self.redo(); }
            if key_r { self.rotate_selection(!shift); }
        }
        if alt && !text_focused {
            if keys.iter().any(|v| *v) {
                if let Some(index) = keys.iter().position(|v| *v) { self.change_bank(index); }
            }
            if arrows[0] { self.step_offset(-1); }
            if arrows[1] { self.step_offset(1); }
            if arrows[2] { self.step_offset(-16); }
            if arrows[3] { self.step_offset(16); }
        } else if !ctrl && !text_focused {
            if let Some(index) = keys.iter().position(|v| *v) { self.paint_index = index.min(self.format.color_count() - 1); }
            if key_g { self.toggle_tool(); }
            if key_b { self.editor_tool = EditorTool::Pencil; self.shape_drag = None; }
            if key_l { self.editor_tool = EditorTool::Line; self.shape_drag = None; }
            if key_u { self.editor_tool = EditorTool::Rectangle; self.shape_drag = None; }
            if key_e { self.editor_tool = EditorTool::Ellipse; self.shape_drag = None; }
        }

        // Use raw wheel events rather than smooth_scroll_delta. The latter is
        // intentionally spread over several frames and could change selection
        // size more than once for a single physical wheel notch.
        let wheel_steps = ctx.input(|i| {
            let Some(pointer) = i.pointer.hover_pos() else { return 0i32; };
            if !self.overview_rect.contains(pointer) && !self.editor_rect.contains(pointer) {
                return 0;
            }

            i.events.iter().map(|event| match event {
                egui::Event::MouseWheel { delta, modifiers, .. }
                    if modifiers.ctrl && delta.y.abs() > f32::EPSILON => {
                        if delta.y < 0.0 { 1 } else { -1 }
                    }
                _ => 0,
            }).sum::<i32>()
        });
        if wheel_steps != 0 {
            self.set_selection_size((self.selection_size as i32 + wheel_steps).clamp(1, 4) as usize);
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(self.tr("menu.file"), |ui| {
                if ui.button(self.tr("file.new")).clicked() { self.request_new(); ui.close(); }
                if ui.button(self.tr("file.open")).clicked() { self.open_dialog(); ui.close(); }
                ui.separator();
                ui.menu_button(self.tr("file.recent"), |ui| {
                    if self.recent_files.is_empty() {
                        ui.label(self.tr("file.no_recent"));
                    } else {
                        for path in self.recent_files.clone() {
                            let fallback_label = self.tr("common.file");
                            let label = path.file_name().and_then(|s| s.to_str()).unwrap_or(&fallback_label);
                            if ui.button(label).on_hover_text(path.display().to_string()).clicked() {
                                self.request_open(path);
                                ui.close();
                            }
                        }
                    }
                });
                ui.separator();
                if ui.button(self.tr("file.save")).clicked() { self.save_file(); ui.close(); }
                if ui.button(self.tr("file.save_as")).clicked() { self.save_file_as(); ui.close(); }
                if ui.button(self.tr("file.close_tab")).clicked() { self.request_close_tab(self.active_tab); ui.close(); }
                if ui.button(self.tr("file.resize")).clicked() {
                    self.resize_size_input = self.document.data.len().to_string();
                    self.show_resize_dialog = true;
                    ui.close();
                }
                ui.separator();
                if ui.button(self.tr("file.export_png")).clicked() { self.export_png(); ui.close(); }
                if ui.button(self.tr("file.quit")).clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); ui.close(); }
            });
            ui.menu_button(self.tr("menu.edit"), |ui| {
                if ui.add_enabled(!self.undo_stack.is_empty(), egui::Button::new(self.tr("edit.undo"))).clicked() { self.undo(); ui.close(); }
                if ui.add_enabled(!self.redo_stack.is_empty(), egui::Button::new(self.tr("edit.redo"))).clicked() { self.redo(); ui.close(); }
                ui.separator();
                if ui.button(self.tr("edit.cut")).clicked() { self.cut_selection(); ui.close(); }
                if ui.button(self.tr("edit.copy")).clicked() { self.copy_selection(); ui.close(); }
                if ui.button(self.tr("edit.paste")).clicked() { self.paste_selection(); ui.close(); }
                ui.separator();
                if ui.button(self.tr("edit.rotate_cw")).clicked() { self.rotate_selection(true); ui.close(); }
                if ui.button(self.tr("edit.rotate_ccw")).clicked() { self.rotate_selection(false); ui.close(); }
                ui.separator();
                if ui.button(self.tr("edit.toggle_fill")).clicked() { self.toggle_tool(); ui.close(); }
                if ui.button(self.tr("tool.pencil")).clicked() { self.editor_tool = EditorTool::Pencil; self.shape_drag = None; ui.close(); }
                if ui.button(self.tr("tool.line")).clicked() { self.editor_tool = EditorTool::Line; self.shape_drag = None; ui.close(); }
                if ui.button(self.tr("tool.rectangle")).clicked() { self.editor_tool = EditorTool::Rectangle; self.shape_drag = None; ui.close(); }
                if ui.button(self.tr("tool.ellipse")).clicked() { self.editor_tool = EditorTool::Ellipse; self.shape_drag = None; ui.close(); }
                ui.separator();
                if ui.button(self.tr("edit.offset_minus_1")).clicked() { self.step_offset(-1); ui.close(); }
                if ui.button(self.tr("edit.offset_plus_1")).clicked() { self.step_offset(1); ui.close(); }
                if ui.button(self.tr("edit.offset_minus_16")).clicked() { self.step_offset(-16); ui.close(); }
                if ui.button(self.tr("edit.offset_plus_16")).clicked() { self.step_offset(16); ui.close(); }
            });
            ui.menu_button(self.tr("menu.view"), |ui| {
                if ui.button(self.tr("view.whole_rom")).clicked() { self.set_data_view(DataView::WholeRom); ui.close(); }
                if ui.add_enabled(self.has_chr_rom(), egui::Button::new(self.tr("view.chr_rom"))).clicked() { self.jump_to_chr(); ui.close(); }
                ui.separator();
                if ui.button(self.tr("view.zoom_in")).clicked() { self.editor_zoom = (self.editor_zoom + 2).min(64); ui.close(); }
                if ui.button(self.tr("view.zoom_out")).clicked() { self.editor_zoom = self.editor_zoom.saturating_sub(2).max(2); ui.close(); }
                if ui.button(self.tr("view.zoom_reset")).clicked() { self.editor_zoom = 16; ui.close(); }
            });
            ui.menu_button(self.tr("menu.palette"), |ui| {
                if ui.button(self.tr("palette.load")).clicked() { self.import_palette(); ui.close(); }
                if ui.button(self.tr("palette.save")).clicked() { self.export_palette(); ui.close(); }
                ui.separator();
                if ui.button(self.tr("palette.remap")).clicked() { self.open_palette_remap(); ui.close(); }
            });
            ui.menu_button(self.tr("menu.format"), |ui| {
                if ui.button(self.tr("format.custom")).clicked() { self.show_custom_dialog = true; ui.close(); }
            });
            ui.menu_button(self.tr("menu.language"), |ui| {
                let languages = self.i18n.languages();
                for (code, name) in languages {
                    if ui.selectable_label(self.i18n.active_code() == code.as_str(), name).clicked() {
                        self.set_language(&code);
                        ui.close();
                    }
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.tr("toolbar.new")).clicked() { self.request_new(); }
            if ui.button(self.tr("toolbar.open")).clicked() { self.open_dialog(); }
            if ui.button(self.tr("toolbar.save")).clicked() { self.save_file(); }
            if ui.button(self.tr("toolbar.png")).on_hover_text(self.tr("toolbar.png_tooltip")).clicked() { self.export_png(); }
            ui.separator();
            ui.label(self.tr("toolbar.format"));
            egui::ComboBox::from_id_salt("tile_format")
                .selected_text(self.format_label(self.format))
                .width(185.0)
                .show_ui(ui, |ui| {
                    for format in FORMATS.iter().chain(crate::user::formats::FORMATS.iter()).copied() {
                        if ui.selectable_label(self.format.key == format.key, self.format_label(format)).clicked() {
                            self.set_format(format);
                        }
                    }
                });
            ui.separator();
            ui.label(self.tr("toolbar.source"));
            if ui.selectable_label(self.data_view == DataView::WholeRom, self.tr("source.rom")).clicked() {
                self.set_data_view(DataView::WholeRom);
            }
            if self.has_chr_rom() {
                if ui.selectable_label(self.data_view == DataView::ChrRom, self.tr("source.chr_rom")).clicked() {
                    self.set_data_view(DataView::ChrRom);
                }
            } else {
                ui.add_enabled(false, egui::Button::new(self.tr("source.chr_rom")))
                    .on_hover_text(self.tr("source.chr_rom_tooltip"));
            }
            ui.separator();
            ui.label(self.tr("toolbar.group"));
            egui::ComboBox::from_id_salt("display_mode")
                .selected_text(self.display_mode_label(self.display_mode))
                .show_ui(ui, |ui| {
                    for mode in [DisplayMode::Tile8x8, DisplayMode::Sprite8x16, DisplayMode::Block16x16] {
                        if ui.selectable_label(self.display_mode == mode, self.display_mode_label(mode)).clicked() {
                            self.display_mode = mode;
                            self.clamp_selection();
                        }
                    }
                });
            ui.separator();
            ui.label(self.tr("toolbar.selection"));
            for n in 1..=4 {
                if ui.selectable_label(self.selection_size == n, format!("{n}×{n}")).clicked() { self.set_selection_size(n); }
            }
            ui.separator();
            ui.label(self.tr("toolbar.tool"));
            for (tool, label) in [
                (EditorTool::Pencil, "✎"),
                (EditorTool::Fill, "▨"),
                (EditorTool::Line, "╱"),
                (EditorTool::Rectangle, "□"),
                (EditorTool::Ellipse, "○"),
            ] {
                if ui.selectable_label(self.editor_tool == tool, label)
                    .on_hover_text(self.tr(tool.label_key())).clicked()
                {
                    self.editor_tool = tool;
                    self.shape_drag = None;
                }
            }
            ui.separator();
            ui.label(self.tr("toolbar.zoom"));
            if ui.small_button("−").clicked() { self.editor_zoom = self.editor_zoom.saturating_sub(2).max(2); }
            ui.label(format!("{} px", self.editor_zoom));
            if ui.small_button("+").clicked() { self.editor_zoom = (self.editor_zoom + 2).min(64); }
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut switch_to = None;
        let mut close_index = None;
        let mut create_new = false;

        ui.horizontal_wrapped(|ui| {
            for index in 0..self.tabs.len() {
                let (title, dirty) = if index == self.active_tab {
                    let name = self.document.path.as_ref()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| if self.startup_placeholder { self.tr("tabs.untitled") } else { format!("{} {}", self.tr("tabs.untitled"), index + 1) });
                    (name, self.document.dirty)
                } else if let Some(tab) = self.tabs[index].as_ref() {
                    let title = tab.document.path.as_ref()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("{} {}", self.tr("tabs.untitled"), index + 1));
                    (title, tab.document.dirty)
                } else {
                    (self.tr("tabs.untitled"), false)
                };
                let label = if dirty { format!("● {title}") } else { title.clone() };
                if ui.selectable_label(index == self.active_tab, label)
                    .on_hover_text(title.clone()).clicked()
                {
                    switch_to = Some(index);
                }
                if ui.small_button("×").on_hover_text(self.trf("tabs.close", &[("title", title.clone())])).clicked() {
                    close_index = Some(index);
                }
                ui.add_space(3.0);
            }
            if ui.button("+").on_hover_text(self.tr("tabs.new")).clicked() {
                create_new = true;
            }
        });

        if self.show_discard_dialog {
            return;
        }
        if let Some(index) = close_index {
            self.request_close_tab(index);
        } else if let Some(index) = switch_to {
            self.activate_tab(index);
        } else if create_new {
            self.request_new();
        }
    }

    fn offset_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.trf("offset.label", &[("source", self.tr(if self.data_view == DataView::WholeRom { "source.rom" } else { "source.chr_rom" }))]));
            let edit = ui.add(egui::TextEdit::singleline(&mut self.offset_input).desired_width(120.0).font(egui::TextStyle::Monospace));
            self.text_input_focused |= edit.has_focus();
            if edit.lost_focus() && (ui.input(|i| i.key_pressed(egui::Key::Enter)) || edit.changed()) {
                if let Some(value) = parse_offset(&self.offset_input) { self.set_offset(value); }
            }
            for (label, amount) in [("−1", -1), ("+1", 1), ("−16", -16), ("+16", 16)] {
                if ui.small_button(label).clicked() { self.step_offset(amount); }
            }
            ui.separator();
            let (start, end) = self.data_bounds();
            let effective_offset = self.offset.clamp(start, end);
            let tile_count = end.saturating_sub(effective_offset) / self.format.bytes_per_tile();
            let (gw, gh) = self.group_shape();
            ui.label(format!(
                "{}  ·  {} tiles  ·  {} BPP  ·  {} B/tile  ·  selected {}×{} @ 0x{:08X}",
                format!("{} / {}", format_size(end.saturating_sub(start)), format_size(self.document.data.len())), tile_count, self.format.bpp,
                self.format.bytes_per_tile(), gw, gh,
                effective_offset + self.selected_tile * self.format.bytes_per_tile()
            ));
        });
    }

    fn overview_panel(&mut self, ui: &mut egui::Ui, ctrl_overview: bool) {
        ui.horizontal(|ui| {
            ui.strong(self.tr("preview.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.small(self.tr("preview.read_only")); });
        });
        ui.separator();
        self.overview_rect = ui.available_rect_before_wrap();
        let source = if ctrl_overview { egui::containers::scroll_area::ScrollSource::NONE } else { egui::containers::scroll_area::ScrollSource::ALL };
        egui::ScrollArea::both()
            .id_salt("tileset_overview_scroll")
            .auto_shrink([false, false])
            .scroll_source(source)
            .show_viewport(ui, |ui, viewport| {
                let count = self.tile_count();
                let tile_px = 8.0 * self.preview_zoom;
                let rows = count.div_ceil(TILE_COLUMNS).max(1);
                let content = Vec2::new(TILE_COLUMNS as f32 * tile_px, rows as f32 * tile_px);
                let (rect, response) = ui.allocate_exact_size(content, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(31, 34, 40));

                let first_row = (viewport.min.y / tile_px).floor().max(0.0) as usize;
                let last_row = ((viewport.max.y / tile_px).ceil() as usize).min(rows);
                let first_col = (viewport.min.x / tile_px).floor().max(0.0) as usize;
                let last_col = ((viewport.max.x / tile_px).ceil() as usize).min(TILE_COLUMNS);
                for row in first_row..last_row {
                    for col in first_col..last_col {
                        let tile_index = row * TILE_COLUMNS + col;
                        if tile_index >= count { break; }
                        self.draw_tile(&painter, tile_index, Pos2::new(rect.min.x + col as f32 * tile_px, rect.min.y + row as f32 * tile_px), self.preview_zoom, true);
                    }
                }

                let (gw, gh) = self.group_shape();
                let sx = (self.selected_tile % TILE_COLUMNS) as f32;
                let sy = (self.selected_tile / TILE_COLUMNS) as f32;
                let selection = Rect::from_min_size(
                    Pos2::new(rect.min.x + sx * tile_px, rect.min.y + sy * tile_px),
                    Vec2::new(gw as f32 * tile_px, gh as f32 * tile_px),
                );
                draw_rect_outline(&painter, selection, Color32::from_rgb(255, 224, 120), 2.0);

                let pointer = response.interact_pointer_pos();
                let active_drag = response.dragged() || response.drag_started();
                if (response.clicked_by(egui::PointerButton::Primary) || active_drag) && pointer.is_some() {
                    if let Some(pos) = pointer {
                        if rect.contains(pos) {
                            let tx = ((pos.x - rect.min.x) / tile_px).floor().max(0.0) as usize;
                            let ty = ((pos.y - rect.min.y) / tile_px).floor().max(0.0) as usize;
                            let tile_index = ty * TILE_COLUMNS + tx;
                            if tile_index < count {
                                self.selected_tile = selection_origin(tile_index, count, gw, gh, TILE_COLUMNS);
                            }
                        }
                    }
                }
            });
    }

    fn editor_panel(&mut self, ui: &mut egui::Ui, ctrl_editor: bool) {
        let (gw, gh) = self.group_shape();
        ui.horizontal(|ui| {
            ui.strong(self.tr("editor.title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.small(self.trf("editor.tile_info", &[("tile", self.selected_tile.to_string()), ("width", gw.to_string()), ("height", gh.to_string())]));
            });
        });
        ui.separator();
        self.editor_rect = ui.available_rect_before_wrap();
        let source = if ctrl_editor { egui::containers::scroll_area::ScrollSource::NONE } else { egui::containers::scroll_area::ScrollSource::ALL };
        egui::ScrollArea::both()
            .id_salt("editor_canvas_scroll")
            .auto_shrink([false, false])
            .scroll_source(source)
            .show(ui, |ui| {
                let tile_px = 8.0 * self.editor_zoom as f32;
                let size = Vec2::new(gw as f32 * tile_px, gh as f32 * tile_px);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(28, 31, 37));

                for y in 0..gh {
                    for x in 0..gw {
                        let tile_index = (self.selected_tile / TILE_COLUMNS + y) * TILE_COLUMNS + (self.selected_tile % TILE_COLUMNS + x);
                        if tile_index >= self.tile_count() { continue; }
                        let origin = Pos2::new(rect.min.x + x as f32 * tile_px, rect.min.y + y as f32 * tile_px);
                        self.draw_tile(&painter, tile_index, origin, self.editor_zoom as f32, false);
                    }
                }

                // Pixel grid at high zoom; base-tile boundaries are always visible.
                if self.editor_zoom >= 5 {
                    for x in 0..=(gw * 8) {
                        let px = rect.min.x + x as f32 * self.editor_zoom as f32;
                        let color = if x % 8 == 0 { Color32::from_gray(90) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 65) };
                        painter.line_segment([Pos2::new(px, rect.min.y), Pos2::new(px, rect.max.y)], Stroke::new(if x % 8 == 0 { 1.4 } else { 0.5 }, color));
                    }
                    for y in 0..=(gh * 8) {
                        let py = rect.min.y + y as f32 * self.editor_zoom as f32;
                        let color = if y % 8 == 0 { Color32::from_gray(90) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 65) };
                        painter.line_segment([Pos2::new(rect.min.x, py), Pos2::new(rect.max.x, py)], Stroke::new(if y % 8 == 0 { 1.4 } else { 0.5 }, color));
                    }
                }
                draw_rect_outline(&painter, rect, Color32::from_rgb(255, 224, 120), 1.5);

                let pointer = ui.input(|i| i.pointer.hover_pos());
                let (primary_down, secondary_down, primary_pressed, primary_released,
                     primary_clicked, secondary_clicked, ctrl_pressed) = ui.input(|i| (
                    i.pointer.button_down(egui::PointerButton::Primary),
                    i.pointer.button_down(egui::PointerButton::Secondary),
                    i.pointer.button_pressed(egui::PointerButton::Primary),
                    i.pointer.button_released(egui::PointerButton::Primary),
                    i.pointer.button_clicked(egui::PointerButton::Primary),
                    i.pointer.button_clicked(egui::PointerButton::Secondary),
                    i.modifiers.ctrl,
                ));
                let zoom = self.editor_zoom as f32;
                let canvas_width = gw * 8;
                let canvas_height = gh * 8;
                let to_local = |pos: Pos2| -> (usize, usize) {
                    let x = ((pos.x - rect.min.x) / zoom).floor().max(0.0) as usize;
                    let y = ((pos.y - rect.min.y) / zoom).floor().max(0.0) as usize;
                    (x.min(canvas_width.saturating_sub(1)), y.min(canvas_height.saturating_sub(1)))
                };
                let inside_pointer = pointer.filter(|pos| rect.contains(*pos));

                if let Some(shape_kind) = self.editor_tool.shape_kind() {
                    if primary_pressed && response.hovered() {
                        if let Some(pos) = inside_pointer {
                            let start = to_local(pos);
                            self.shape_drag = Some(ShapeDrag {
                                start,
                                end: start,
                                value: self.paint_index as u8,
                                tool: shape_kind,
                            });
                        }
                    }

                    if let Some(drag) = self.shape_drag.as_mut() {
                        if primary_down || primary_released {
                            if let Some(pos) = pointer {
                                drag.end = to_local(pos);
                            }
                        }
                    }

                    if primary_released {
                        if let Some(drag) = self.shape_drag.take() {
                            self.apply_shape(drag);
                        }
                    }

                    if let Some(drag) = self.shape_drag.as_ref() {
                        let points = rasterize_shape(drag.tool, canvas_width, canvas_height, drag.start, drag.end);
                        let color = self.palette_banks[self.active_bank]
                            .get(drag.value as usize)
                            .copied().unwrap_or(Color32::WHITE);
                        let [r, g, b, _] = color.to_srgba_unmultiplied();
                        let preview = Color32::from_rgba_unmultiplied(r, g, b, 190);
                        for (x, y) in points {
                            let pixel_rect = Rect::from_min_size(
                                Pos2::new(rect.min.x + x as f32 * zoom, rect.min.y + y as f32 * zoom),
                                Vec2::splat(zoom),
                            );
                            painter.rect_filled(pixel_rect.shrink(zoom * 0.08), CornerRadius::ZERO, preview);
                        }
                    }
                } else {
                    self.shape_drag = None;
                    if let Some(pos) = inside_pointer {
                        let (local_x, local_y) = to_local(pos);
                        let tile_x = local_x / 8;
                        let tile_y = local_y / 8;
                        let tile_index = (self.selected_tile / TILE_COLUMNS + tile_y) * TILE_COLUMNS
                            + (self.selected_tile % TILE_COLUMNS + tile_x);
                        let pixel_x = local_x % 8;
                        let pixel_y = local_y % 8;

                        if ctrl_pressed && primary_clicked {
                            if tile_index < self.tile_count() {
                                let byte_offset = self.offset + tile_index * self.format.bytes_per_tile();
                                let pixels = self.format.decode(&self.document.data, byte_offset);
                                self.paint_index = pixels[pixel_y][pixel_x] as usize;
                            }
                        } else if self.editor_tool == EditorTool::Fill {
                            if primary_clicked || secondary_clicked {
                                let replacement = if secondary_clicked { 0 } else { self.paint_index as u8 };
                                self.fill_selection(local_x, local_y, replacement);
                            }
                        } else {
                            let do_paint = response.clicked() || response.dragged()
                                || (response.hovered() && (primary_down || secondary_down));
                            if do_paint && tile_index < self.tile_count() {
                                let value = if secondary_down || secondary_clicked { 0 } else { self.paint_index as u8 };
                                let before = self.capture_tile_bytes(tile_index);
                                let byte_offset = self.offset + tile_index * self.format.bytes_per_tile();
                                let changes = self.format.set_pixel(&mut self.document.data, byte_offset, pixel_x, pixel_y, value);
                                if !changes.is_empty() {
                                    self.document.dirty = true;
                                    self.commit_history(before);
                                }
                            }
                        }
                    }
                }
            });
    }

    fn draw_tile(&self, painter: &egui::Painter, tile_index: usize, origin: Pos2, zoom: f32, tile_grid: bool) {
        let pixels = self.format.decode(&self.document.data, self.offset + tile_index * self.format.bytes_per_tile());
        for y in 0..8 {
            for x in 0..8 {
                let index = pixels[y][x] as usize;
                let colors = &self.palette_banks[self.active_bank];
                let color = colors.get(index).copied().unwrap_or(Color32::WHITE);
                let pixel_rect = Rect::from_min_size(
                    Pos2::new(origin.x + x as f32 * zoom, origin.y + y as f32 * zoom),
                    Vec2::splat(zoom),
                );
                painter.rect_filled(pixel_rect, CornerRadius::ZERO, color);
            }
        }
        if tile_grid {
            let tile_rect = Rect::from_min_size(origin, Vec2::splat(8.0 * zoom));
            draw_rect_outline(painter, tile_rect, Color32::from_rgba_unmultiplied(0, 0, 0, 110), 0.6);
        }
    }

    fn palette_panel(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(198.0);
        ui.set_max_width(224.0);
        ui.group(|ui| {
            ui.strong(self.tr("palette.title"));
            ui.add_space(3.0);
            egui::ComboBox::from_id_salt("palette_preset")
                .selected_text(self.palette_preset_label(&self.preset_name))
                .width(170.0)
                .show_ui(ui, |ui| {
                    let mut names: Vec<String> = PRESET_NAMES.iter().map(|name| (*name).to_string()).collect();
                    names.extend(crate::user::palettes::PALETTES.iter().map(|palette| palette.name.to_string()));
                    names.extend(self.imported_palette_names.iter().cloned());
                    for name in names {
                        if ui.selectable_label(self.preset_name == name, self.palette_preset_label(&name)).clicked() {
                            self.change_preset(&name);
                        }
                    }
                });
            ui.horizontal(|ui| {
                if ui.small_button(self.tr("palette.load_short")).on_hover_text(self.tr("palette.load_tooltip")).clicked() {
                    self.import_palette();
                }
                if ui.small_button(self.tr("palette.save_short")).on_hover_text(self.tr("palette.save_tooltip")).clicked() {
                    self.export_palette();
                }
                if ui.small_button(self.tr("palette.remap_short")).on_hover_text(self.tr("palette.remap_tooltip")).clicked() {
                    self.open_palette_remap();
                }
            });
            ui.add_space(5.0);
            egui::ScrollArea::vertical()
                .id_salt("palette_banks_scroll")
                .max_height(260.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for bank in 0..4 {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(self.active_bank == bank, format!("P{}", bank + 1)).clicked() {
                                self.change_bank(bank);
                            }
                            ui.label(self.trf("palette.colors", &[("count", self.palette_banks[bank].len().to_string())]));
                        });
                        let colors: Vec<Color32> = self.palette_banks[bank]
                            .iter().take(self.format.color_count()).copied().collect();
                        egui::Grid::new(("palette_grid", bank))
                            .num_columns(16)
                            .spacing(Vec2::ZERO)
                            .show(ui, |ui| {
                                for (index, color) in colors.iter().copied().enumerate() {
                                    let selected = self.active_bank == bank && self.paint_index == index;
                                    let button = egui::Button::new("")
                                        .fill(color)
                                        .corner_radius(CornerRadius::ZERO)
                                        .stroke(if selected { Stroke::new(2.0, Color32::YELLOW) } else { Stroke::new(0.5, Color32::from_gray(70)) });
                                    if ui.add_sized(Vec2::new(12.0, 12.0), button)
                                        .on_hover_text(self.trf("palette.slot_tooltip", &[("bank", (bank + 1).to_string()), ("color", (index + 1).to_string())])).clicked()
                                    {
                                        self.active_bank = bank;
                                        self.paint_index = index;
                                    }
                                    if (index + 1) % 16 == 0 {
                                        ui.end_row();
                                    }
                                }
                                if !colors.len().is_multiple_of(16) {
                                    ui.end_row();
                                }
                            });
                        ui.add_space(3.0);
                    }

                    if self.source_palette_colors.len() > self.format.color_count() {
                        ui.separator();
                        ui.label(self.trf("palette.source_colors", &[("count", self.source_palette_colors.len().to_string())]));
                        ui.small(self.tr("palette.source_help"));
                        let source_colors = self.source_palette_colors.clone();
                        egui::Grid::new("imported_source_palette_grid")
                            .num_columns(16)
                            .spacing(Vec2::ZERO)
                            .show(ui, |ui| {
                                for (index, color) in source_colors.iter().copied().enumerate() {
                                    let response = ui.add_sized(
                                        Vec2::new(11.0, 11.0),
                                        egui::Button::new("")
                                            .fill(color)
                                            .corner_radius(CornerRadius::ZERO)
                                            .stroke(Stroke::new(0.5, Color32::from_gray(70))),
                                    ).on_hover_text(self.trf("palette.source_tooltip", &[("index", format!("{index:02X}"))]));
                                    if response.clicked() {
                                        self.palette_banks[self.active_bank][self.paint_index] = color;
                                        self.palette_overrides.insert(self.preset_name.clone(), self.palette_banks.clone());
                                    }
                                    if (index + 1).is_multiple_of(16) {
                                        ui.end_row();
                                    }
                                }
                                if !source_colors.len().is_multiple_of(16) {
                                    ui.end_row();
                                }
                            });
                    }
                });
            ui.separator();
            ui.label(self.trf("palette.active_color", &[("color", (self.paint_index + 1).to_string())]));
            let color_changed = {
                let color = &mut self.palette_banks[self.active_bank][self.paint_index];
                ui.color_edit_button_srgba(color).changed()
            };
            if color_changed {
                self.palette_overrides.insert(self.preset_name.clone(), self.palette_banks.clone());
            }
            ui.add_space(4.0);
            ui.small(self.tr("palette.shortcut_help"));
        });
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.strong(self.tr("tools.title"));
            let tool_detail = match self.editor_tool {
                EditorTool::Pencil => "tools.detail.pencil",
                EditorTool::Fill => "tools.detail.fill",
                EditorTool::Line => "tools.detail.line",
                EditorTool::Rectangle => "tools.detail.rectangle",
                EditorTool::Ellipse => "tools.detail.ellipse",
            };
            ui.label(self.tr(tool_detail));
            ui.label(self.tr("help.sample"));
            ui.label(self.tr("help.tools"));
            ui.label(self.tr("help.shapes"));
            ui.separator();
            ui.label(self.tr("help.clipboard"));
            ui.label(self.tr("help.undo"));
            ui.label(self.tr("help.rotate"));
            ui.separator();
            ui.label(self.tr("help.selection"));
            ui.label(self.tr("help.zoom"));
            ui.separator();
            ui.label(self.tr("help.offset"));
            ui.label(self.tr("help.tabs"));
        });
    }

    fn palette_remap_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut remap) = self.palette_remap.take() else { return; };
        let mut is_open = true;
        let mut apply = false;
        let mut reset = false;
        let mut cancel = false;

        egui::Window::new(self.tr("remap.title"))
            .open(&mut is_open)
            .default_size([1050.0, 760.0])
            .min_size([720.0, 520.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(self.tr("remap.description"));
                let mapped_pixels = remap_pixel_ids(&remap.original_pixels, &remap.mapping);

                ui.columns(2, |columns| {
                    draw_indexed_preview(
                        &mut columns[0], &self.tr("remap.original"), &remap.original_pixels,
                        remap.width, remap.height, &self.palette_banks[self.active_bank], None,
                        &self.tr("common.no_preview"),
                    );
                    draw_indexed_preview(
                        &mut columns[1], &self.tr("remap.modified"), &mapped_pixels,
                        remap.width, remap.height, &self.palette_banks[self.active_bank], None,
                        &self.tr("common.no_preview"),
                    );
                });

                ui.separator();
                ui.strong(self.tr("remap.mapping"));
                ui.label(self.tr("remap.mapping_help"));
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    egui::Grid::new("palette_remap_mapping_grid")
                        .num_columns(4)
                        .spacing(Vec2::new(12.0, 4.0))
                        .show(ui, |ui| {
                            for source in 0..remap.mapping.len() {
                                let source_color = self.palette_banks[self.active_bank]
                                    .get(source).copied().unwrap_or(Color32::WHITE);
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        Vec2::new(18.0, 18.0),
                                        egui::Button::new("").fill(source_color).corner_radius(CornerRadius::ZERO),
                                    );
                                    ui.label(self.trf("remap.source_id", &[("id", format!("{source:02X}"))]));
                                    egui::ComboBox::from_id_salt(("palette_remap_target", source))
                                        .selected_text(format!("{:02X}", remap.mapping[source]))
                                        .width(52.0)
                                        .show_ui(ui, |ui| {
                                            for target in 0..remap.mapping.len() {
                                                let target_color = self.palette_banks[self.active_bank]
                                                    .get(target).copied().unwrap_or(Color32::WHITE);
                                                ui.horizontal(|ui| {
                                                    ui.add_sized(
                                                        Vec2::new(12.0, 12.0),
                                                        egui::Button::new("").fill(target_color).corner_radius(CornerRadius::ZERO),
                                                    );
                                                    ui.selectable_value(
                                                        &mut remap.mapping[source], target as u8,
                                                        format!("{target:02X}"),
                                                    );
                                                });
                                            }
                                        });
                                });
                                if (source + 1).is_multiple_of(4) { ui.end_row(); }
                            }
                        });
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(self.tr("remap.reset")).clicked() { reset = true; }
                    ui.separator();
                    if ui.button(self.tr("remap.apply")).clicked() { apply = true; }
                    if ui.button(self.tr("common.cancel")).clicked() { cancel = true; }
                });
            });

        if reset {
            for (index, target) in remap.mapping.iter_mut().enumerate() {
                *target = index as u8;
            }
        }
        if apply {
            self.apply_palette_remap(remap);
        } else if is_open && !cancel {
            self.palette_remap = Some(remap);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.palette_remap_dialog(ctx);
        if self.show_new_dialog {
            egui::Window::new(self.tr("new.title"))
                .collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(self.tr("new.size"));
                    let size_edit = ui.text_edit_singleline(&mut self.new_size_input);
                    self.text_input_focused |= size_edit.has_focus();
                    ui.label(self.tr("new.fill"));
                    let fill_edit = ui.text_edit_singleline(&mut self.new_fill_input);
                    self.text_input_focused |= fill_edit.has_focus();
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("new.create")).clicked() {
                            if let Some(size) = self.new_size_input.trim().parse::<usize>().ok().filter(|v| *v <= MAX_FILE_SIZE) {
                                let fill = parse_byte(&self.new_fill_input).unwrap_or(0);
                                self.create_workspace_tab(size, fill);
                                self.show_new_dialog = false;
                            } else {
                                self.error_message = Some(self.tr("error.invalid_size"));
                            }
                        }
                        if ui.button(self.tr("common.cancel")).clicked() { self.show_new_dialog = false; }
                    });
                });
        }
        if self.show_resize_dialog {
            egui::Window::new(self.tr("resize.title"))
                .collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(self.trf("resize.current", &[("size", self.document.data.len().to_string())]));
                    ui.label(self.tr("resize.new"));
                    let size_edit = ui.text_edit_singleline(&mut self.resize_size_input);
                    self.text_input_focused |= size_edit.has_focus();
                    ui.label(self.tr("resize.fill"));
                    let fill_edit = ui.text_edit_singleline(&mut self.resize_fill_input);
                    self.text_input_focused |= fill_edit.has_focus();
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("resize.apply")).clicked() {
                            if let Some(size) = self.resize_size_input.trim().parse::<usize>().ok().filter(|v| *v <= MAX_FILE_SIZE) {
                                let old = self.document.data.len();
                                if size < old {
                                    self.pending_resize_target = Some(size);
                                } else {
                                    let fill = parse_byte(&self.resize_fill_input).unwrap_or(0);
                                    self.document.resize(size, fill);
                                    self.clear_history();
                                    let switched_to_rom = self.refresh_view_after_resize();
                                    self.show_resize_dialog = false;
                                    let mut message = self.trf("status.size_changed", &[("old", format_size(old)), ("new", format_size(size)), ("suffix", String::new())]);
                                    if switched_to_rom { message.push(' '); message.push_str(&self.tr("status.resize_fallback_to_rom")); }
                                    self.set_status(message);
                                }
                            } else {
                                self.error_message = Some(self.tr("error.invalid_size"));
                            }
                        }
                        if ui.button(self.tr("common.cancel")).clicked() { self.show_resize_dialog = false; }
                    });
                });
        }
        if let Some(target_size) = self.pending_resize_target {
            egui::Window::new(self.tr("truncate.title"))
                .collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(self.trf("truncate.message", &[("count", self.document.data.len().saturating_sub(target_size).to_string())]));
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("truncate.confirm")).clicked() {
                            let old = self.document.data.len();
                            self.document.resize(target_size, 0);
                            self.clear_history();
                            let switched_to_rom = self.refresh_view_after_resize();
                            self.pending_resize_target = None;
                            self.show_resize_dialog = false;
                            let mut message = self.trf("status.size_changed", &[("old", format_size(old)), ("new", format_size(target_size)), ("suffix", String::new())]);
                            if switched_to_rom { message.push(' '); message.push_str(&self.tr("status.resize_fallback_to_rom")); }
                            self.set_status(message);
                        }
                        if ui.button(self.tr("common.cancel")).clicked() { self.pending_resize_target = None; }
                    });
                });
        }
        if self.show_custom_dialog {
            egui::Window::new(self.tr("custom.title"))
                .collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(self.tr("custom.bpp"));
                    ui.add(egui::Slider::new(&mut self.custom_bpp, 1..=8).text("BPP"));
                    ui.label(self.tr("custom.layout"));

                    // Resolve translated labels before mutably borrowing custom_layout.
                    // Calling self.tr() inside selectable_value() would borrow all of
                    // `self` immutably while `&mut self.custom_layout` is still active.
                    let sequential_label = self.tr("format.sequential");
                    let interleaved_label = self.tr("format.interleaved");
                    let paired_label = self.tr("format.paired");
                    let selected_layout_label = match self.custom_layout {
                        TileLayout::Sequential => sequential_label.clone(),
                        TileLayout::Interleaved => interleaved_label.clone(),
                        TileLayout::Paired => paired_label.clone(),
                    };

                    egui::ComboBox::from_id_salt("custom_layout")
                        .selected_text(selected_layout_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.custom_layout,
                                TileLayout::Sequential,
                                sequential_label,
                            );
                            ui.selectable_value(
                                &mut self.custom_layout,
                                TileLayout::Interleaved,
                                interleaved_label,
                            );
                            ui.selectable_value(
                                &mut self.custom_layout,
                                TileLayout::Paired,
                                paired_label,
                            );
                        });
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("common.apply")).clicked() {
                            self.set_format(custom_format(self.custom_bpp, self.custom_layout));
                            self.show_custom_dialog = false;
                        }
                        if ui.button(self.tr("common.cancel")).clicked() { self.show_custom_dialog = false; }
                    });
                });
        }
        if self.show_discard_dialog {
            egui::Window::new(self.tr("discard.title"))
                .collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(self.tr("discard.message"));
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("discard.save")).clicked() {
                            self.save_file();
                            if !self.document.dirty {
                                self.show_discard_dialog = false;
                                self.finish_pending_action();
                            }
                        }
                        if ui.button(self.tr("discard.discard")).clicked() {
                            self.show_discard_dialog = false;
                            self.document.dirty = false;
                            self.finish_pending_action();
                        }
                        if ui.button(self.tr("discard.cancel")).clicked() {
                            self.pending_action = None;
                            self.show_discard_dialog = false;
                        }
                    });
                });
        }
        if let Some(message) = self.error_message.clone() {
            egui::Window::new(self.tr("app.name"))
                .collapsible(false).resizable(true).show(ctx, |ui| {
                    ui.label(message);
                    if ui.button(self.tr("common.ok")).clicked() { self.error_message = None; }
                });
        }
    }

    fn finish_pending_action(&mut self) {
        match self.pending_action.take() {
            Some(PendingAction::CloseActiveTab) => self.close_active_tab(),
            None => {}
        }
    }
}

impl eframe::App for ChrApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.text_input_focused = false;
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let ctrl = ctx.input(|i| i.modifiers.ctrl);
        let ctrl_overview = ctrl && pointer.is_some_and(|p| self.overview_rect.contains(p));
        let ctrl_editor = ctrl && pointer.is_some_and(|p| self.editor_rect.contains(p));

        ui.vertical(|ui| {
            self.menu_bar(ui, &ctx);
            ui.separator();
            self.toolbar(ui);
            ui.separator();
            self.tab_bar(ui);
            ui.separator();
            self.offset_bar(ui);
            ui.separator();

            let available = ui.available_size();
            let status_height = 24.0;
            let main_height = (available.y - status_height - 6.0).max(100.0);
            ui.allocate_ui_with_layout(
                Vec2::new(available.x, main_height),
                egui::Layout::left_to_right(egui::Align::Min),
                |main| {
                    let left_width = (main.available_width() * 0.34).clamp(300.0, 620.0);
                    main.allocate_ui_with_layout(
                        Vec2::new(left_width, main.available_height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |left| self.overview_panel(left, ctrl_overview),
                    );
                    main.separator();
                    // Keep the right-hand workspace at the full height of the main
                    // content area. Measuring `right.available_size().y` from inside
                    // `horizontal` can return only the row's intrinsic height. That
                    // used to make the editor ScrollArea only a short strip, leaving
                    // the rest of the window blank. Give both columns the known parent
                    // height so the editor receives the complete viewport.
                    let right_size = main.available_size();
                    main.allocate_ui_with_layout(
                        right_size,
                        egui::Layout::top_down(egui::Align::Min),
                        |right| {
                            right.horizontal(|right| {
                                let palette_width = 222.0;
                                let editor_width = (right.available_width() - palette_width - 8.0).max(100.0);
                                right.allocate_ui_with_layout(
                                    Vec2::new(editor_width, right_size.y),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |editor| self.editor_panel(editor, ctrl_editor),
                                );
                                right.separator();
                                right.allocate_ui_with_layout(
                                    Vec2::new(palette_width, right_size.y),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |palette| self.palette_panel(palette),
                                );
                            });
                        },
                    );
                },
            );
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(if self.document.dirty { self.tr("status.modified") } else { self.tr("status.ready") });
                ui.separator();
                ui.label(&self.status);
            });
        });

        self.dialogs(&ctx);
        self.handle_shortcuts(&ctx);
        self.update_title(ctx.clone());
        if self.document.dirty { ctx.request_repaint(); }
    }
}

fn draw_indexed_preview(
    ui: &mut egui::Ui,
    title: &str,
    pixels: &[u8],
    width: usize,
    height: usize,
    palette: &[Color32],
    mapping: Option<&[u8]>,
    empty_label: &str,
) {
    ui.strong(title);
    if width == 0 || height == 0 || pixels.len() != width.saturating_mul(height) {
        ui.label(empty_label);
        return;
    }

    let available_width = ui.available_width().max(80.0);
    let zoom_x = available_width / width as f32;
    let zoom_y = 300.0 / height as f32;
    let zoom = zoom_x.min(zoom_y).clamp(1.0, 12.0);
    let size = Vec2::new(width as f32 * zoom, height as f32 * zoom);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    for y in 0..height {
        for x in 0..width {
            let source = pixels[y * width + x];
            let index = mapping.and_then(|table| table.get(source as usize).copied()).unwrap_or(source) as usize;
            let color = palette.get(index).copied().unwrap_or(Color32::WHITE);
            let pixel_rect = Rect::from_min_size(
                Pos2::new(rect.min.x + x as f32 * zoom, rect.min.y + y as f32 * zoom),
                Vec2::splat(zoom),
            );
            painter.rect_filled(pixel_rect, CornerRadius::ZERO, color);
        }
    }
    ui.small(format!("{} × {} px", width, height));
}

fn draw_rect_outline(painter: &egui::Painter, rect: Rect, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
    painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
}

fn parse_offset(text: &str) -> Option<usize> {
    let value = text.trim();
    if let Some(hex) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).ok()
    } else {
        usize::from_str_radix(value, 16).ok()
    }
}

fn parse_byte(text: &str) -> Option<u8> {
    let value = text.trim().trim_start_matches("0x").trim_start_matches("0X");
    u8::from_str_radix(value, 16).ok()
}

fn safe_file_stem(value: &str) -> String {
    let cleaned: String = value.chars().map(|character| {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
            character
        } else {
            '_'
        }
    }).collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "palette".into() } else { trimmed.to_string() }
}

fn format_size(size: usize) -> String {
    if size < 1024 { return format!("{size} B"); }
    if size < 1024 * 1024 { return format!("{:.1} KiB", size as f64 / 1024.0); }
    format!("{:.1} MiB", size as f64 / (1024.0 * 1024.0))
}

fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(path) = std::env::var_os("APPDATA") { return PathBuf::from(path).join("CHRstudioDX"); }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") { return PathBuf::from(home).join("Library/Application Support/CHRstudioDX"); }
    }
    if let Some(home) = std::env::var_os("HOME") { return PathBuf::from(home).join(".config/chrstudiodx"); }
    PathBuf::from(".")
}

fn recent_file_path() -> PathBuf { config_dir().join("recent.txt") }

fn load_recent_files() -> Vec<PathBuf> {
    fs::read_to_string(recent_file_path())
        .map(|s| s.lines().filter(|line| !line.trim().is_empty()).take(3).map(PathBuf::from).collect())
        .unwrap_or_default()
}

fn store_recent_files(paths: &[PathBuf]) {
    let path = recent_file_path();
    if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
    let text = paths.iter().take(3).map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>().join("\n");
    let _ = fs::write(path, text);
}


fn is_pristine_startup_placeholder(state: &TabState) -> bool {
    state.startup_placeholder && !state.document.dirty && state.document.path.is_none()
}

#[cfg(test)]
mod startup_placeholder_tests {
    use super::*;

    #[test]
    fn untouched_startup_document_is_replaceable() {
        let mut state = TabState::new(BinaryDocument::new_workspace());
        state.startup_placeholder = true;
        assert!(is_pristine_startup_placeholder(&state));
    }

    #[test]
    fn edited_startup_document_is_preserved() {
        let mut state = TabState::new(BinaryDocument::new_workspace());
        state.startup_placeholder = true;
        state.document.dirty = true;
        assert!(!is_pristine_startup_placeholder(&state));
    }

    #[test]
    fn saved_startup_document_is_preserved() {
        let mut state = TabState::new(BinaryDocument::new_workspace());
        state.startup_placeholder = true;
        state.document.path = Some(PathBuf::from("saved.chr"));
        assert!(!is_pristine_startup_placeholder(&state));
    }

    #[test]
    fn regular_new_document_is_not_a_startup_placeholder() {
        let state = TabState::new(BinaryDocument::new_workspace());
        assert!(!is_pristine_startup_placeholder(&state));
    }
}
