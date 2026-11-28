pub mod highlight;

use gpui::{
    App, AppContext as _, Context, FocusHandle, Global, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, Menu, MenuItem, ParentElement as _, PathPromptOptions, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, WindowAppearance, WindowOptions, actions,
    div, hsla, point, px,
};
use mdhtml::{
    Document, Options, parse,
    resolve::{BakeOptions, RefsMode, bake_document},
};
use mdhtml2gpui::{Anchors, Style, mdhtml2gpui_anchored};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

actions!(rustymd, [OpenFile, CloseWindow, Quit]);

/// Whether the viewer follows the OS appearance or forces light/dark mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl Global for ThemeMode {}

/// Page colours and body font inherited by rendered Markdown.
pub struct Theme {
    pub font: SharedString,
    pub bg: Hsla,
    pub fg: Hsla,
}

impl Global for Theme {}

pub fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark)
}

fn resolve_dark(appearance: WindowAppearance, cx: &App) -> bool {
    match cx.try_global::<ThemeMode>().copied().unwrap_or_default() {
        ThemeMode::System => is_dark(appearance),
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    }
}

fn installed_font(names: &[&str], cx: &App) -> SharedString {
    let all = cx.text_system().all_font_names();
    names.iter().find(|n| all.iter().any(|a| a == *n)).unwrap_or(&names[0]).to_string().into()
}

/// Configures the page [`Theme`] and [`mdhtml2gpui::Style`] globals for light or dark mode.
pub fn init_theme(dark: bool, cx: &mut App) {
    let mono_font = installed_font(&["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono", "Menlo", "Consolas"], cx);
    let font = installed_font(&["Noto Sans", "Liberation Sans", "DejaVu Sans", "Helvetica", "Segoe UI"], cx);
    let (bg, fg) = if dark {
        (hsla(0.61, 0.15, 0.08, 1.), hsla(0.61, 0.1, 0.88, 1.))
    } else {
        (hsla(0., 0., 1., 1.), hsla(0.61, 0.15, 0.15, 1.))
    };
    cx.set_global(Theme { font, bg, fg });
    cx.set_global(Style {
        mono_font,
        highlight: Some(highlight::highlighter(dark)),
        on_link: Some(Rc::new(handle_link)),
        ..if dark { Style::dark() } else { Style::default() }
    });
}

/// Registers application keybindings, global action handlers, and menus.
pub fn init_app(cx: &mut App) {
    cx.bind_keys([
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-o", OpenFile, None),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-w", CloseWindow, Some("Viewer")),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-q", Quit, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-o", OpenFile, None),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-w", CloseWindow, Some("Viewer")),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-q", Quit, None),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &OpenFile, cx| {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a Markdown or notebook file".into()),
        });
        cx.spawn(async move |cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            cx.update(|cx| open_path(&path, cx));
        })
        .detach();
    });
    cx.set_menus([
        Menu::new("RustyMD").items([MenuItem::action("Quit RustyMD", Quit)]),
        Menu::new("File").items([
            MenuItem::action("Open…", OpenFile),
            MenuItem::action("Close Window", CloseWindow),
        ]),
    ]);
}

/// Parses Markdown with `mdhtml`, bakes cross-references and numbering leniently, and resolves
/// relative image URLs against `base_dir` when provided.
pub fn parse_markdown_in(src: &str, base_dir: Option<&Path>) -> Document {
    let mut doc = parse(src, &Options { implicit_figures: true, ..Default::default() });
    let _ = bake_document(&mut doc, &BakeOptions { refs: RefsMode::Lenient, ..Default::default() });
    if let Some(dir) = base_dir {
        let _ = doc.map_urls(&mut |url, is_image| {
            if !is_image || url.starts_with("data:") || url.contains("://") || Path::new(url).is_absolute() {
                return Ok::<_, ()>(None);
            }
            Ok(Some(dir.join(url).to_string_lossy().into_owned()))
        });
    }
    doc
}

pub fn parse_markdown(src: &str) -> Document {
    parse_markdown_in(src, None)
}

/// Converts a Jupyter notebook or SolveIt dialog (`.ipynb` JSON) to Markdown with `aihist` and bakes it.
pub fn parse_ipynb_in(src: &str, base_dir: Option<&Path>) -> Result<Document, String> {
    let nb: Value = serde_json::from_str(src).map_err(|e| format!("invalid notebook JSON: {e}"))?;
    if !nb.is_object() || !nb["cells"].is_array() {
        return Err("missing top-level `cells` array".into());
    }
    let lang = nb["metadata"]["kernelspec"]["language"].as_str()
        .or_else(|| nb["metadata"]["language_info"]["name"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("python");
    Ok(parse_markdown_in(&aihist::dlg2md_nb(&nb, lang, false, false), base_dir))
}

/// Decodes a `file://` URL (such as macOS Finder "Open With..." URLs) into a local path.
pub fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

/// Opens a RustyMD window showing `path`, or the empty hint when `None`.
pub fn open_viewer_window(path: Option<&Path>, cx: &mut App) {
    let path = path.map(Path::to_path_buf);
    cx.open_window(
        WindowOptions { app_id: Some("rustymd".into()), ..WindowOptions::default() },
        move |window, cx| {
            init_theme(resolve_dark(window.appearance(), cx), cx);
            window
                .observe_window_appearance(|window, cx| {
                    if cx.try_global::<ThemeMode>().copied().unwrap_or_default() == ThemeMode::System {
                        init_theme(is_dark(window.appearance()), cx);
                        window.refresh();
                    }
                })
                .detach();
            let view = cx.new(|cx| match &path {
                Some(path) => Viewer::from_path(path, cx),
                None => Viewer::empty(cx),
            });
            let title = view.read(cx).title().to_string();
            let focus = view.read(cx).focus_handle().clone();
            window.set_window_title(&title);
            window.focus(&focus, cx);
            view
        },
    )
    .expect("failed to open RustyMD window");
}

/// Opens `path` in an existing empty window if one exists, otherwise opens a new window.
pub fn open_path(path: &Path, cx: &mut App) {
    for handle in cx.windows() {
        let Some(handle) = handle.downcast::<Viewer>() else { continue };
        let reused = handle
            .update(cx, |viewer, window, cx| {
                if !viewer.is_empty() {
                    return false;
                }
                viewer.load_path(path);
                window.set_window_title(viewer.title());
                cx.notify();
                true
            })
            .unwrap_or(false);
        if reused {
            cx.activate(true);
            return;
        }
    }
    open_viewer_window(Some(path), cx);
    cx.activate(true);
}

fn is_ipynb(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ipynb"))
}

fn is_viewer_file(path: &Path) -> bool {
    is_ipynb(path)
        || path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn handle_link(url: &str, window: &mut Window, cx: &mut App) {
    if let Some(id) = url.strip_prefix('#') {
        if let Some(view) = window.root::<Viewer>().flatten() {
            view.read(cx).scroll_to_anchor(id, window);
        }
        return;
    }
    if let Some(path) = file_url_to_path(url).filter(|p| is_viewer_file(p)) {
        open_path(&path, cx);
        return;
    }
    if !url.contains("://") && !url.starts_with("mailto:") {
        let path_part = url.split(['#', '?']).next().unwrap_or(url);
        let resolved = if Path::new(path_part).is_absolute() {
            Some(PathBuf::from(path_part))
        } else {
            window.root::<Viewer>().flatten().and_then(|v| v.read(cx).base_dir.as_ref().map(|d| d.join(path_part)))
        };
        if let Some(path) = resolved.filter(|p| is_viewer_file(p)) {
            open_path(&path, cx);
            return;
        }
    }
    cx.open_url(url);
}

fn read_path(path: &Path) -> (String, Document, Option<PathBuf>, Option<SharedString>) {
    let title = path.file_name().and_then(|n| n.to_str()).unwrap_or("RustyMD").to_string();
    let base_dir = fs::canonicalize(path)
        .ok()
        .as_deref()
        .unwrap_or(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf);
    match fs::read_to_string(path) {
        Ok(src) if is_ipynb(path) => match parse_ipynb_in(&src, base_dir.as_deref()) {
            Ok(doc) => (title, doc, base_dir, None),
            Err(err) => (title, parse_markdown(""), base_dir, Some(format!("Could not read {}: {err}", path.display()).into())),
        },
        Ok(src) => (title, parse_markdown_in(&src, base_dir.as_deref()), base_dir, None),
        Err(err) => (title, parse_markdown(""), base_dir, Some(format!("Could not read {}: {err}", path.display()).into())),
    }
}

const EMPTY_HINT: &str = if cfg!(target_os = "macos") {
    "Open a Markdown or notebook file with Cmd+O or pass a file path on the command line."
} else {
    "Open a Markdown or notebook file with Ctrl+O or pass a file path on the command line."
};

/// Read-only Markdown viewer backed by `mdhtml2gpui`.
pub struct Viewer {
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    generation: usize,
    doc_id: SharedString,
    title: SharedString,
    doc: Document,
    base_dir: Option<PathBuf>,
    anchors: Rc<Anchors>,
    error: Option<SharedString>,
    empty: bool,
}

impl Viewer {
    pub fn empty(cx: &mut Context<Self>) -> Self {
        Self::from_doc("RustyMD", parse_markdown(EMPTY_HINT), None, None, true, cx)
    }

    pub fn from_markdown(title: impl Into<SharedString>, src: &str, cx: &mut Context<Self>) -> Self {
        Self::from_doc(title, parse_markdown(src), None, None, false, cx)
    }

    pub fn from_path(path: impl AsRef<Path>, cx: &mut Context<Self>) -> Self {
        let (title, doc, base_dir, error) = read_path(path.as_ref());
        Self::from_doc(title, doc, base_dir, error, false, cx)
    }

    fn from_doc(
        title: impl Into<SharedString>,
        doc: Document,
        base_dir: Option<PathBuf>,
        error: Option<SharedString>,
        empty: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            scroll_handle: ScrollHandle::new(),
            generation: 0,
            doc_id: "doc-0".into(),
            title: title.into(),
            doc,
            base_dir,
            anchors: Rc::default(),
            error,
            empty,
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle { &self.focus_handle }

    pub fn scroll_handle(&self) -> &ScrollHandle { &self.scroll_handle }

    pub fn anchors(&self) -> &Rc<Anchors> { &self.anchors }

    pub fn title(&self) -> &str { self.title.as_ref() }

    pub fn is_empty(&self) -> bool { self.empty }

    pub fn error(&self) -> Option<&str> { self.error.as_deref() }

    pub fn scroll_to_anchor(&self, id: &str, window: &mut Window) -> bool {
        let Some(b) = self.anchors.get(id) else { return false };
        let scroll = &self.scroll_handle;
        let min_y = (-scroll.max_offset().y).min(px(0.));
        let y = (scroll.offset().y + scroll.bounds().top() - b.top() + px(16.)).clamp(min_y, px(0.));
        scroll.set_offset(point(scroll.offset().x, y));
        window.refresh();
        true
    }

    pub fn load_markdown(&mut self, title: impl Into<SharedString>, src: &str) {
        self.set_doc(title, parse_markdown(src), None, None);
    }

    pub fn load_path(&mut self, path: &Path) {
        let (title, doc, base_dir, error) = read_path(path);
        self.set_doc(title, doc, base_dir, error);
    }

    fn set_doc(&mut self, title: impl Into<SharedString>, doc: Document, base_dir: Option<PathBuf>, error: Option<SharedString>) {
        self.generation += 1;
        self.doc_id = format!("doc-{}", self.generation).into();
        self.title = title.into();
        self.doc = doc;
        self.base_dir = base_dir;
        self.anchors = Rc::default();
        self.error = error;
        self.empty = false;
        self.scroll_handle.set_offset(point(px(0.), px(0.)));
    }

    fn on_close_window(&mut self, _: &CloseWindow, window: &mut Window, _: &mut Context<Self>) {
        window.remove_window();
    }
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let content = match &self.error {
            Some(err) => {
                self.anchors = Rc::default();
                div().id("error").text_color(hsla(0., 0.75, 0.5, 1.)).child(err.clone()).into_any_element()
            }
            None => {
                let (el, anchors) = mdhtml2gpui_anchored(self.doc_id.clone(), &self.doc, cx);
                self.anchors = anchors;
                el.into_any_element()
            }
        };
        div()
            .id("viewer")
            .key_context("Viewer")
            .track_focus(&self.focus_handle)
            .track_scroll(&self.scroll_handle)
            .on_action(cx.listener(Self::on_close_window))
            .size_full()
            .overflow_y_scroll()
            .bg(theme.bg)
            .text_color(theme.fg)
            .font_family(theme.font.clone())
            .child(div().max_w(px(760.)).mx_auto().p_6().child(content))
    }
}
