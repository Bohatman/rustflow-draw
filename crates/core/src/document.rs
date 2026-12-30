//! Multi-page workspaces (Draw.io tabbed pages) and interactive Minimap calculations.

use crate::command::CommandHistory;
use crate::scene::{NodeId, PageId, SceneGraph};
use crate::selection::SelectionState;
use crate::{Point, Rect, Viewport};
use serde::{Deserialize, Serialize};

fn default_show_grid() -> bool {
    true
}

fn default_embed_height() -> f32 {
    260.0
}

fn default_pov_zoom() -> f32 {
    1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageKind {
    #[default]
    Diagram,
    Document,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DocStatus {
    #[default]
    Draft,
    InReview,
    Approved,
    Deprecated,
}

impl DocStatus {
    pub fn label(&self) -> &'static str {
        match self {
            DocStatus::Draft => "DRAFT",
            DocStatus::InReview => "IN REVIEW",
            DocStatus::Approved => "APPROVED",
            DocStatus::Deprecated => "DEPRECATED",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            DocStatus::Draft => DocStatus::InReview,
            DocStatus::InReview => DocStatus::Approved,
            DocStatus::Approved => DocStatus::Deprecated,
            DocStatus::Deprecated => DocStatus::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DocCalloutKind {
    #[default]
    Info,
    Note,
    Warning,
    Success,
}

impl DocCalloutKind {
    pub fn label(&self) -> &'static str {
        match self {
            DocCalloutKind::Info => "Info",
            DocCalloutKind::Note => "Note",
            DocCalloutKind::Warning => "Warning",
            DocCalloutKind::Success => "Success",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            DocCalloutKind::Info => DocCalloutKind::Note,
            DocCalloutKind::Note => DocCalloutKind::Warning,
            DocCalloutKind::Warning => DocCalloutKind::Success,
            DocCalloutKind::Success => DocCalloutKind::Info,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableCellStyle {
    /// Optional cell background color as `[r, g, b]`.
    #[serde(default)]
    pub bg: Option<[u8; 3]>,
    /// Optional text color as `[r, g, b]`.
    #[serde(default)]
    pub text_color: Option<[u8; 3]>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DocBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
    },
    Callout {
        #[serde(default)]
        tone: DocCalloutKind,
        #[serde(default)]
        title: String,
        text: String,
    },
    Checklist {
        #[serde(default)]
        items: Vec<(bool, String)>,
    },
    Code {
        #[serde(default)]
        language: String,
        code: String,
    },
    Table {
        #[serde(default)]
        headers: Vec<String>,
        #[serde(default)]
        rows: Vec<Vec<String>>,
        /// Per-cell styles keyed by `"h:<col>"` for headers and `"r:<row>:<col>"` for body cells.
        #[serde(default)]
        cell_styles: std::collections::BTreeMap<String, TableCellStyle>,
    },
    Divider,
    /// Live interactive reference to a Diagram page/tab in this same workbook.
    DiagramRef {
        page_id: PageId,
        #[serde(default)]
        caption: String,
        #[serde(default = "default_embed_height")]
        height: f32,
        /// Optional Section or Node ID to auto-frame (focus POV) in this embedded view.
        #[serde(default)]
        focus_node_id: Option<NodeId>,
        /// Extra zoom multiplier relative to fit/focus view (`1.0` = auto-fit, up to `4.0`).
        #[serde(default = "default_pov_zoom")]
        pov_zoom: f32,
        /// World-space pan offset `[dx, dy]` from the fit/focus center.
        #[serde(default)]
        pov_pan: [f32; 2],
        /// Optional Diagram Scenario ID to render for this embedded view (`None` = Base diagram).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scenario_id: Option<String>,
        /// Optional per-zone Scenario selections (`scope_section_id -> scenario_id`) for multi/nested scenarios.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        scenario_selections: std::collections::BTreeMap<NodeId, String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocContent {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub status: DocStatus,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub blocks: Vec<DocBlock>,
}

impl Default for DocContent {
    fn default() -> Self {
        Self::starter("Architecture Design Document", None)
    }
}

impl DocContent {
    pub fn starter(title: impl Into<String>, _first_diagram_page_id: Option<PageId>) -> Self {
        Self {
            title: title.into(),
            subtitle: String::new(),
            status: DocStatus::Draft,
            author: String::new(),
            blocks: vec![DocBlock::Paragraph {
                text: String::new(),
            }],
        }
    }
}

/// Canvas background & theme metadata attached to a saved document file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasBackgroundMeta {
    #[serde(default)]
    pub bg_style: String,
    #[serde(default = "default_show_grid")]
    pub show_grid: bool,
    #[serde(default)]
    pub theme_mode: String,
}

impl Default for CanvasBackgroundMeta {
    fn default() -> Self {
        Self {
            bg_style: "dots".to_string(),
            show_grid: true,
            theme_mode: "light".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Page {
    pub id: PageId,
    pub name: String,
    pub kind: PageKind,
    pub doc: DocContent,
    pub scene: SceneGraph,
    pub viewport: Viewport,
    pub history: CommandHistory,
    pub selection: SelectionState,
}

impl Page {
    pub fn new(id: PageId, name: impl Into<String>, width: f32, height: f32) -> Self {
        let name_str = name.into();
        Self {
            id,
            doc: DocContent::starter(name_str.clone(), None),
            name: name_str,
            kind: PageKind::Diagram,
            scene: SceneGraph::new(),
            viewport: Viewport::new(width, height),
            history: CommandHistory::new(256),
            selection: SelectionState::new(),
        }
    }

    pub fn new_document(
        id: PageId,
        name: impl Into<String>,
        width: f32,
        height: f32,
        first_diagram_page_id: Option<PageId>,
    ) -> Self {
        let name_str = name.into();
        Self {
            id,
            doc: DocContent::starter(name_str.clone(), first_diagram_page_id),
            name: name_str,
            kind: PageKind::Document,
            scene: SceneGraph::new(),
            viewport: Viewport::new(width, height),
            history: CommandHistory::new(256),
            selection: SelectionState::new(),
        }
    }
}

/// Multi-page diagram document matching Draw.io's multi-tabbed structure.
#[derive(Debug, Clone)]
pub struct Document {
    pub title: String,
    pub canvas_bg: Option<CanvasBackgroundMeta>,
    pages: Vec<Page>,
    active_page_id: PageId,
    next_page_id: PageId,
    default_size: (f32, f32),
}

impl Default for Document {
    fn default() -> Self {
        Self::new("Untitled Diagram", 1280.0, 720.0)
    }
}

impl Document {
    pub fn new(title: impl Into<String>, width: f32, height: f32) -> Self {
        let first_page = Page::new(1, "Page-1", width, height);
        Self {
            title: title.into(),
            canvas_bg: None,
            pages: vec![first_page],
            active_page_id: 1,
            next_page_id: 2,
            default_size: (width, height),
        }
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn pages_mut(&mut self) -> &mut [Page] {
        &mut self.pages
    }

    pub fn active_page_id(&self) -> PageId {
        self.active_page_id
    }

    pub fn active_page(&self) -> &Page {
        self.pages
            .iter()
            .find(|p| p.id == self.active_page_id)
            .unwrap_or(&self.pages[0])
    }

    pub fn active_page_mut(&mut self) -> &mut Page {
        let active_id = self.active_page_id;
        if let Some(pos) = self.pages.iter().position(|p| p.id == active_id) {
            &mut self.pages[pos]
        } else {
            &mut self.pages[0]
        }
    }

    pub fn add_page(&mut self, name: impl Into<String>) -> PageId {
        let id = self.next_page_id;
        self.next_page_id = self.next_page_id.saturating_add(1);
        let (w, h) = self.default_size;
        self.pages.push(Page::new(id, name, w, h));
        self.active_page_id = id;
        id
    }

    pub fn add_doc_page(&mut self, name: impl Into<String>) -> PageId {
        let first_diagram_id = self
            .pages
            .iter()
            .find(|p| p.kind == PageKind::Diagram)
            .map(|p| p.id);
        let id = self.next_page_id;
        self.next_page_id = self.next_page_id.saturating_add(1);
        let (w, h) = self.default_size;
        self.pages.push(Page::new_document(id, name, w, h, first_diagram_id));
        self.active_page_id = id;
        id
    }

    pub fn switch_page(&mut self, page_id: PageId) -> bool {
        if self.pages.iter().any(|p| p.id == page_id) {
            self.active_page_id = page_id;
            true
        } else {
            false
        }
    }

    pub fn rename_page(&mut self, page_id: PageId, new_name: impl Into<String>) -> bool {
        if let Some(p) = self.pages.iter_mut().find(|p| p.id == page_id) {
            p.name = new_name.into();
            true
        } else {
            false
        }
    }

    pub fn remove_page(&mut self, page_id: PageId) -> bool {
        if self.pages.len() <= 1 {
            return false;
        }
        let Some(pos) = self.pages.iter().position(|p| p.id == page_id) else {
            return false;
        };
        self.pages.remove(pos);
        if self.active_page_id == page_id {
            self.active_page_id = self.pages[pos.saturating_sub(1)].id;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MinimapNodeBox {
    pub node_id: NodeId,
    pub rect: Rect,
}

/// Interactive floating Minimap state with viewport frustum box and node thumbnails.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimapSnapshot {
    pub minimap_width: f32,
    pub minimap_height: f32,
    pub world_envelope: Rect,
    pub scale: f32,
    pub viewport_frustum_rect: Rect,
    pub node_boxes: Vec<MinimapNodeBox>,
}

impl MinimapSnapshot {
    pub fn compute(
        scene: &SceneGraph,
        viewport: &Viewport,
        minimap_width: f32,
        minimap_height: f32,
    ) -> Self {
        let visible_world = viewport.visible_world_rect();
        let world_envelope = match scene.world_bounds() {
            Some(bounds) => bounds.union(&visible_world).expand(40.0),
            None => visible_world.expand(40.0),
        };

        let scale_x = minimap_width / world_envelope.width.max(1.0);
        let scale_y = minimap_height / world_envelope.height.max(1.0);
        let scale = scale_x.min(scale_y);

        let map_rect = |r: &Rect| -> Rect {
            Rect::new(
                (r.x - world_envelope.x) * scale,
                (r.y - world_envelope.y) * scale,
                (r.width * scale).max(2.0),
                (r.height * scale).max(2.0),
            )
        };

        let viewport_frustum_rect = map_rect(&visible_world);
        let node_boxes = scene
            .nodes()
            .iter()
            .map(|n| MinimapNodeBox {
                node_id: n.id,
                rect: map_rect(&n.bounds),
            })
            .collect();

        Self {
            minimap_width,
            minimap_height,
            world_envelope,
            scale,
            viewport_frustum_rect,
            node_boxes,
        }
    }

    /// Convert a click/drag point inside the minimap into a world-space center for viewport panning.
    pub fn minimap_point_to_world(&self, minimap_pt: Point) -> Point {
        Point::new(
            self.world_envelope.x + minimap_pt.x / self.scale.max(1e-5),
            self.world_envelope.y + minimap_pt.y / self.scale.max(1e-5),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Node;

    #[test]
    fn document_multi_page_tabs_and_minimap_frustum() {
        let mut doc = Document::new("Architecture Spec", 1280.0, 720.0);
        assert_eq!(doc.pages().len(), 1);
        doc.active_page_mut()
            .scene
            .insert_node(Node::new_react_flow_card(
                1,
                "Gateway",
                Rect::new(100.0, 100.0, 180.0, 80.0),
            ));

        let page2 = doc.add_page("Page-2: Data Pipeline");
        assert_eq!(doc.pages().len(), 2);
        assert_eq!(doc.active_page_id(), page2);
        assert!(doc.active_page().scene.nodes().is_empty());

        doc.switch_page(1);
        let page1 = doc.active_page();
        let minimap = MinimapSnapshot::compute(&page1.scene, &page1.viewport, 200.0, 140.0);
        assert_eq!(minimap.node_boxes.len(), 1);
        assert!(minimap.viewport_frustum_rect.width > 0.0);
    }
}
