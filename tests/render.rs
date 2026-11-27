use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};
use rustymd::{Viewer, init_theme};
use std::path::Path;

const SAMPLE: &str = r#"# Heading

Paragraph with **strong** text.

```rust
fn main() {}
```

| A | B |
|:--|:--|
| 1 | 2 |

::: details
### More

Hidden body.
:::
"#;

#[gpui::test]
fn viewer_renders_markdown_and_resets_panel_state_on_reload(cx: &mut TestAppContext) {
    cx.update(|cx| init_theme(false, cx));
    let window = cx.add_window(|_, cx| Viewer::from_markdown("sample.md", SAMPLE, cx));
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    for sel in ["doc-0/heading", "doc-0/paragraph", "doc-0/code", "doc-0/table", "doc-0/panel"] {
        assert!(cx.debug_bounds(sel).is_some(), "{sel} not drawn");
    }
    assert!(cx.debug_bounds("doc-0/panel/body").is_none());

    let summary: Bounds<Pixels> = cx.debug_bounds("doc-0/panel/summary").expect("panel summary bounds");
    cx.simulate_click(summary.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("doc-0/panel/body").is_some());

    window
        .update(cx, |viewer, _, cx| {
            viewer.load_markdown("second.md", SAMPLE);
            cx.notify();
        })
        .expect("reload viewer");
    cx.run_until_parked();
    assert!(cx.debug_bounds("doc-1/panel/body").is_none());
}

#[gpui::test]
fn missing_file_sets_error_without_panicking(cx: &mut TestAppContext) {
    cx.update(|cx| init_theme(false, cx));
    let missing = Path::new("/nonexistent-rustymd-test-file.md");
    let window = cx.add_window(|_, cx| Viewer::from_path(missing, cx));
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    let err = window.read_with(cx, |viewer, _| viewer.error().map(str::to_string)).expect("read viewer");
    assert!(err.as_deref().is_some_and(|m| m.contains("nonexistent-rustymd-test-file.md")));
}

#[test]
fn file_url_to_path_decodes_local_urls() {
    use rustymd::file_url_to_path;
    use std::path::PathBuf;

    assert_eq!(file_url_to_path("file:///Users/me/My%20Doc.md"), Some(PathBuf::from("/Users/me/My Doc.md")));
    assert_eq!(file_url_to_path("file://localhost/tmp/caf%C3%A9.md"), Some(PathBuf::from("/tmp/café.md")));
    assert_eq!(file_url_to_path("https://example.com/a.md"), None);
    assert_eq!(file_url_to_path("file://remote/a.md"), None);
}

#[gpui::test]
fn open_path_reuses_empty_window_then_opens_new_window(cx: &mut TestAppContext) {
    use rustymd::{open_path, open_viewer_window};

    cx.update(|cx| open_viewer_window(None, cx));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);

    cx.update(|cx| open_path(Path::new("/nonexistent-first.md"), cx));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);

    cx.update(|cx| open_path(Path::new("/nonexistent-second.md"), cx));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);
}
