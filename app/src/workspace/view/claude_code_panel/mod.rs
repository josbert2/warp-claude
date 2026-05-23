use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use warp_core::ui::Icon;
use warpui::elements::{
    ClippedScrollStateHandle, ClippedScrollable, Container, CrossAxisAlignment, Element, Fill,
    Flex, Hoverable, MainAxisSize, MouseStateHandle, ParentElement, ScrollbarWidth, Shrinkable,
    Text,
};
use warpui::{AppContext, Entity, ModelHandle, SingletonEntity, TypedActionView, View, ViewContext};

use crate::appearance::Appearance;
use crate::claude_code::discovery::{discover_projects, DiscoveryConfig};
use crate::claude_code::sessions::{read_sessions, ClaudeSession};

// ── Events ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum ClaudeCodePanelEvent {
    OpenProject { path: PathBuf },
    OpenSession { path: PathBuf, session_id: String },
}

// ── Actions ───────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum ClaudeCodePanelAction {
    Refresh,
    ToggleProject(PathBuf),
    OpenProject(PathBuf),
    OpenSession { path: PathBuf, session_id: String },
}

// ── Model ─────────────────────────────────────────────────────────────────────

pub struct ClaudeCodePanelModel {
    pub config: DiscoveryConfig,
    projects: Vec<PathBuf>,
    expanded: HashSet<PathBuf>,
    sessions_cache: HashMap<PathBuf, Vec<ClaudeSession>>,
}

impl Entity for ClaudeCodePanelModel {
    type Event = ();
}

impl ClaudeCodePanelModel {
    pub fn new(config: DiscoveryConfig) -> Self {
        let projects = discover_projects(&config);
        Self {
            config,
            projects,
            expanded: HashSet::new(),
            sessions_cache: HashMap::new(),
        }
    }

    pub fn refresh(&mut self) {
        self.projects = discover_projects(&self.config);
        self.sessions_cache.clear();
    }

    pub fn toggle(&mut self, path: &PathBuf) {
        if self.expanded.contains(path) {
            self.expanded.remove(path);
        } else {
            self.expanded.insert(path.clone());
            if !self.sessions_cache.contains_key(path) {
                let sessions = read_sessions(path);
                self.sessions_cache.insert(path.clone(), sessions);
            }
        }
    }

    pub fn projects(&self) -> &[PathBuf] {
        &self.projects
    }

    pub fn is_expanded(&self, path: &PathBuf) -> bool {
        self.expanded.contains(path)
    }

    pub fn sessions_for(&self, path: &PathBuf) -> Option<&[ClaudeSession]> {
        self.sessions_cache.get(path).map(|v| v.as_slice())
    }
}

// ── View ──────────────────────────────────────────────────────────────────────

pub struct ClaudeCodePanelView {
    model: ModelHandle<ClaudeCodePanelModel>,
    scroll_state: ClippedScrollStateHandle,
    project_handles: Vec<(PathBuf, MouseStateHandle)>,
    session_handles: Vec<(PathBuf, String, MouseStateHandle)>,
}

impl ClaudeCodePanelView {
    pub fn new(config: DiscoveryConfig, ctx: &mut ViewContext<Self>) -> Self {
        let model = ctx.add_model(|_| ClaudeCodePanelModel::new(config));
        ctx.subscribe_to_model(&model, |me, _, _event, ctx| {
            me.rebuild_row_handles(ctx);
            ctx.notify();
        });
        let mut view = Self {
            model,
            scroll_state: ClippedScrollStateHandle::new(),
            project_handles: Vec::new(),
            session_handles: Vec::new(),
        };
        view.rebuild_row_handles(ctx);
        view
    }

    fn rebuild_row_handles(&mut self, ctx: &ViewContext<Self>) {
        let model = self.model.as_ref(ctx);
        self.project_handles = model
            .projects()
            .iter()
            .map(|p| (p.clone(), MouseStateHandle::default()))
            .collect();
        self.session_handles = model
            .projects()
            .iter()
            .filter(|p| model.is_expanded(p))
            .flat_map(|p| {
                model
                    .sessions_for(p)
                    .unwrap_or(&[])
                    .iter()
                    .map(|s| (p.clone(), s.id.clone(), MouseStateHandle::default()))
                    .collect::<Vec<_>>()
            })
            .collect();
    }
}

// ── Row renderers ─────────────────────────────────────────────────────────────

fn render_project_row(
    path: &PathBuf,
    is_expanded: bool,
    mouse: MouseStateHandle,
    app: &AppContext,
) -> Box<dyn Element> {
    let appearance = Appearance::as_ref(app);
    let theme = appearance.theme();
    let bg = theme.background();
    let path_clone = path.clone();
    let path_for_toggle = path.clone();

    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .to_string();
    let chevron = if is_expanded { Icon::ChevronDown } else { Icon::ChevronRight };

    Hoverable::new(mouse, move |is_hovered| {
        let row_bg: Fill = if is_hovered.is_hovered() { theme.surface_overlay_1().into() } else { Fill::None };

        let chevron_el = chevron
            .to_warpui_icon(theme.sub_text_color(bg))
            .finish();
        let folder_el = Icon::FolderClosed
            .to_warpui_icon(theme.main_text_color(bg))
            .finish();
        let label = Text::new_inline(name, appearance.ui_font_family(), appearance.ui_font_size())
            .with_color(theme.main_text_color(bg).into_solid())
            .finish();

        let mut row = Flex::row();
        row.add_child(Container::new(chevron_el).with_padding_right(2.).finish());
        row.add_child(Container::new(folder_el).with_padding_right(6.).finish());
        row.add_child(Shrinkable::new(1., label).finish());

        Container::new(
            row.with_cross_axis_alignment(CrossAxisAlignment::Center)
                .with_main_axis_size(MainAxisSize::Max)
                .finish(),
        )
        .with_vertical_padding(4.)
        .with_horizontal_padding(8.)
        .with_background(row_bg)
        .finish()
    })
    .on_click(move |ctx, _, _| {
        ctx.dispatch_typed_action(ClaudeCodePanelAction::ToggleProject(path_for_toggle.clone()));
    })
    .on_right_click(move |ctx, _, _| {
        ctx.dispatch_typed_action(ClaudeCodePanelAction::OpenProject(path_clone.clone()));
    })
    .finish()
}

fn render_session_row(
    project_path: &PathBuf,
    session: &ClaudeSession,
    mouse: MouseStateHandle,
    app: &AppContext,
) -> Box<dyn Element> {
    let appearance = Appearance::as_ref(app);
    let theme = appearance.theme();
    let bg = theme.background();
    let title = session.title.clone();
    let session_id = session.id.clone();
    let path_clone = project_path.clone();

    Hoverable::new(mouse, move |is_hovered| {
        let row_bg: Fill = if is_hovered.is_hovered() { theme.surface_overlay_1().into() } else { Fill::None };

        let chat_el = Icon::Conversation
            .to_warpui_icon(theme.sub_text_color(bg))
            .finish();
        let label = Text::new_inline(
            title,
            appearance.ui_font_family(),
            appearance.ui_font_size() - 1.,
        )
        .with_color(theme.sub_text_color(bg).into_solid())
        .finish();

        let mut row = Flex::row();
        row.add_child(Container::new(chat_el).with_padding_right(6.).finish());
        row.add_child(Shrinkable::new(1., label).finish());

        Container::new(
            row.with_cross_axis_alignment(CrossAxisAlignment::Center)
                .with_main_axis_size(MainAxisSize::Max)
                .finish(),
        )
        .with_vertical_padding(3.)
        .with_padding_left(24.)
        .with_padding_right(8.)
        .with_background(row_bg)
        .finish()
    })
    .on_click(move |ctx, _, _| {
        ctx.dispatch_typed_action(ClaudeCodePanelAction::OpenSession {
            path: path_clone.clone(),
            session_id: session_id.clone(),
        });
    })
    .finish()
}

// ── View impl ─────────────────────────────────────────────────────────────────

impl View for ClaudeCodePanelView {
    fn ui_name() -> &'static str {
        "ClaudeCodePanel"
    }

    fn render(&self, app: &AppContext) -> Box<dyn Element> {
        let appearance = Appearance::as_ref(app);
        let theme = appearance.theme();
        let model = self.model.as_ref(app);

        if model.projects().is_empty() {
            return Container::new(
                Text::new_inline(
                    "No projects found.\nAdd a folder in settings.",
                    appearance.ui_font_family(),
                    appearance.ui_font_size(),
                )
                .with_color(theme.sub_text_color(theme.background()).into_solid())
                .finish(),
            )
            .with_uniform_padding(12.)
            .finish();
        }

        let mut col = Flex::column();

        for (path, mouse) in &self.project_handles {
            let is_expanded = model.is_expanded(path);
            col.add_child(render_project_row(path, is_expanded, mouse.clone(), app));

            if is_expanded {
                if let Some(sessions) = model.sessions_for(path) {
                    for session in sessions {
                        let mouse = self
                            .session_handles
                            .iter()
                            .find(|(p, id, _)| p == path && id == &session.id)
                            .map(|(_, _, m)| m.clone())
                            .unwrap_or_default();
                        col.add_child(render_session_row(path, session, mouse, app));
                    }
                }
            }
        }

        ClippedScrollable::vertical(
            self.scroll_state.clone(),
            col.with_main_axis_size(MainAxisSize::Min).finish(),
            ScrollbarWidth::Auto,
            theme.nonactive_ui_detail().into(),
            theme.active_ui_detail().into(),
            Fill::None,
        )
        .with_overlayed_scrollbar()
        .finish()
    }
}

impl Entity for ClaudeCodePanelView {
    type Event = ClaudeCodePanelEvent;
}

impl TypedActionView for ClaudeCodePanelView {
    type Action = ClaudeCodePanelAction;

    fn handle_action(&mut self, action: &ClaudeCodePanelAction, ctx: &mut ViewContext<Self>) {
        match action {
            ClaudeCodePanelAction::Refresh => {
                self.model.update(ctx, |model, _ctx| model.refresh());
                self.rebuild_row_handles(ctx);
                ctx.notify();
            }
            ClaudeCodePanelAction::ToggleProject(path) => {
                let p = path.clone();
                self.model.update(ctx, |model, _ctx| model.toggle(&p));
                self.rebuild_row_handles(ctx);
                ctx.notify();
            }
            ClaudeCodePanelAction::OpenProject(path) => {
                ctx.emit(ClaudeCodePanelEvent::OpenProject { path: path.clone() });
            }
            ClaudeCodePanelAction::OpenSession { path, session_id } => {
                ctx.emit(ClaudeCodePanelEvent::OpenSession {
                    path: path.clone(),
                    session_id: session_id.clone(),
                });
            }
        }
    }
}
