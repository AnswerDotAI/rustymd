use gpui::{
    App, AppContext as _, Context, FocusHandle, Global, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement as _, PathPromptOptions, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, WindowAppearance, WindowOptions, actions,
    div, hsla, px,
};
use mdhtml::{Document, Options, parse};
use mdhtml2gpui::{Style, mdhtml2gpui};
use std::{
    fs,
    path::{Path, PathBuf},
};

actions!(rustymd, [OpenFile]);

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
    cx.set_global(Style { mono_font, ..if dark { Style::dark() } else { Style::default() } });
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-o", OpenFile, Some("Viewer")),
        #[cfg(not(target_os = "macos"))]
        KeyBinding::new("ctrl-o", OpenFile, Some("Viewer")),
    ]);
}

pub fn parse_markdown(src: &str) -> Document {
    parse(src, &Options { implicit_figures: true, ..Default::default() })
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
            init_theme(is_dark(window.appearance()), cx);
            window
                .observe_window_appearance(|window, cx| {
                    init_theme(is_dark(window.appearance()), cx);
                    window.refresh();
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

fn read_path(path: &Path) -> (String, String, Option<SharedString>) {
    let title = path.file_name().and_then(|n| n.to_str()).unwrap_or("RustyMD").to_string();
    match fs::read_to_string(path) {
        Ok(src) => (title, src, None),
        Err(err) => (title, String::new(), Some(format!("Could not read {}: {err}", path.display()).into())),
    }
}

const EMPTY_HINT: &str = if cfg!(target_os = "macos") {
    "Open a Markdown file with Cmd+O or pass a file path on the command line."
} else {
    "Open a Markdown file with Ctrl+O or pass a file path on the command line."
};

/// Read-only Markdown viewer backed by `mdhtml2gpui`.
pub struct Viewer {
    focus_handle: FocusHandle,
    generation: usize,
    doc_id: SharedString,
    title: SharedString,
    doc: Document,
    error: Option<SharedString>,
    empty: bool,
}

impl Viewer {
    pub fn empty(cx: &mut Context<Self>) -> Self {
        Self::new("RustyMD", EMPTY_HINT, None, true, cx)
    }

    pub fn from_markdown(title: impl Into<SharedString>, src: &str, cx: &mut Context<Self>) -> Self {
        Self::new(title, src, None, false, cx)
    }

    pub fn from_path(path: impl AsRef<Path>, cx: &mut Context<Self>) -> Self {
        let (title, src, error) = read_path(path.as_ref());
        Self::new(title, &src, error, false, cx)
    }

    fn new(
        title: impl Into<SharedString>,
        src: &str,
        error: Option<SharedString>,
        empty: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            generation: 0,
            doc_id: "doc-0".into(),
            title: title.into(),
            doc: parse_markdown(src),
            error,
            empty,
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle { &self.focus_handle }

    pub fn title(&self) -> &str { self.title.as_ref() }

    pub fn is_empty(&self) -> bool { self.empty }

    pub fn error(&self) -> Option<&str> { self.error.as_deref() }

    pub fn load_markdown(&mut self, title: impl Into<SharedString>, src: &str) {
        self.set_document(title, src, None);
    }

    pub fn load_path(&mut self, path: &Path) {
        let (title, src, error) = read_path(path);
        self.set_document(title, &src, error);
    }

    fn set_document(&mut self, title: impl Into<SharedString>, src: &str, error: Option<SharedString>) {
        self.generation += 1;
        self.doc_id = format!("doc-{}", self.generation).into();
        self.title = title.into();
        self.doc = parse_markdown(src);
        self.error = error;
        self.empty = false;
    }

    fn on_open_file(&mut self, _: &OpenFile, _: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a Markdown file".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                this.load_path(&path);
                window.set_window_title(this.title());
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Viewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<Theme>();
        let content = match &self.error {
            Some(err) => div().id("error").text_color(hsla(0., 0.75, 0.5, 1.)).child(err.clone()).into_any_element(),
            None => mdhtml2gpui(self.doc_id.clone(), &self.doc, cx).into_any_element(),
        };
        div()
            .id("viewer")
            .key_context("Viewer")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_open_file))
            .size_full()
            .overflow_y_scroll()
            .bg(theme.bg)
            .text_color(theme.fg)
            .font_family(theme.font.clone())
            .child(div().max_w(px(760.)).mx_auto().p_6().child(content))
    }
}
