use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};
use mdhtml::{Block, Inline};
use rustymd::{
    CloseWindow, OpenFile, Quit, Viewer, file_url_to_path, highlight::highlight_code, init_app,
    init_theme, open_path, open_viewer_window, parse_ipynb_in, parse_markdown_in,
};
use std::path::{Path, PathBuf};

const SAMPLE: &str = r#"# Heading

Paragraph with **strong** text.

```rust
fn main() { println!("hi"); }
```

| A | B |
|:--|:--|
| 1 | 2 |

::: details
### More

Hidden body.
:::
"#;

#[test]
fn syntax_highlighting_covers_core_languages_and_themes() {
    let cases = [
        ("rust", "pub fn add(a: i32, b: i32) -> i32 { a + b }"),
        ("python", "def greet(name: str) -> str:\n    return f'hi {name}'"),
        ("bash", "for f in *.md; do echo \"$f\"; done"),
        ("typescript", "export const count: number = 42;"),
        ("json", "{\"ok\": true, \"n\": 3}"),
        ("toml", "[profile.dist]\nstrip = true"),
        ("yaml", "name: CI\non: [push]"),
        ("markdown", "# Title\n\n```python\nprint('x')\n```\n"),
        ("diff", "-old\n+new\n"),
    ];
    for (lang, code) in cases {
        for dark in [false, true] {
            let runs = highlight_code(Some(lang), code, dark);
            assert!(!runs.is_empty(), "{lang} (dark={dark}) produced no highlight spans");
            let mut prev_end = 0usize;
            for (range, _) in &runs {
                assert!(range.start < range.end && range.end <= code.len(), "{lang}: bad range {range:?}");
                assert!(code.is_char_boundary(range.start) && code.is_char_boundary(range.end));
                assert!(range.start >= prev_end, "{lang}: overlapping range {range:?} after {prev_end}");
                prev_end = range.end;
            }
        }
    }

    let light_rust = highlight_code(Some("rust"), "let x = \"hi\";", false);
    let dark_rust = highlight_code(Some("rust"), "let x = \"hi\";", true);
    assert_ne!(light_rust, dark_rust, "light and dark themes should produce distinct colours");

    assert!(highlight_code(None, "plain text", false).is_empty());
    assert!(highlight_code(Some("plain"), "plain text", false).is_empty());
    assert!(highlight_code(Some("not_a_real_lang"), "fn x() {}", false).is_empty());
}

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
fn panel_variants_respect_open_closed_and_fixed_disclosure(cx: &mut TestAppContext) {
    cx.update(|cx| init_theme(false, cx));

    let open_doc = "::: {.details open=\"\"}\n### Starts open\n\nVisible body.\n:::\n";
    let window = cx.add_window(|_, cx| Viewer::from_markdown("open.md", open_doc, cx));
    let cx_open = &mut VisualTestContext::from_window(*window, cx);
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-0/panel/body").is_some(), "open details should start expanded");

    let summary = cx_open.debug_bounds("doc-0/panel/summary").expect("open summary bounds");
    cx_open.simulate_click(summary.center(), Modifiers::default());
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-0/panel/body").is_none(), "clicking open summary should collapse");

    let fixed_doc = "::: {.callout-warning}\n### Fixed warning\n\nAlways shown.\n:::\n";
    window
        .update(cx_open, |viewer, _, cx| {
            viewer.load_markdown("fixed.md", fixed_doc);
            cx.notify();
        })
        .expect("load fixed callout");
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-1/panel/body").is_some());
    let summary = cx_open.debug_bounds("doc-1/panel/summary").expect("fixed summary bounds");
    cx_open.simulate_click(summary.center(), Modifiers::default());
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-1/panel/body").is_some(), "fixed callout must stay open on click");

    let collapsible_callout = "::: {.callout-note collapse=\"true\"}\n### Collapsed note\n\nHidden note.\n:::\n";
    window
        .update(cx_open, |viewer, _, cx| {
            viewer.load_markdown("callout.md", collapsible_callout);
            cx.notify();
        })
        .expect("load collapsible callout");
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-2/panel/body").is_none());
    let summary = cx_open.debug_bounds("doc-2/panel/summary").expect("callout summary bounds");
    cx_open.simulate_click(summary.center(), Modifiers::default());
    cx_open.run_until_parked();
    assert!(cx_open.debug_bounds("doc-2/panel/body").is_some());

    let short_h = f32::from(summary.size.height);
    let long_doc = format!(
        "::: {{.details}}\n### `py(code=\"{}\") -> \"ok\"`\n\nBody.\n:::\n",
        "very_long_tool_argument_token ".repeat(12)
    );
    window.update(cx_open, |viewer, _, cx| { viewer.load_markdown("long.md", &long_doc); cx.notify(); }).expect("load long details");
    cx_open.run_until_parked();
    let long_summary = cx_open.debug_bounds("doc-3/panel/summary").expect("long summary bounds");
    let panel = cx_open.debug_bounds("doc-3/panel").expect("long panel bounds");
    assert!(f32::from(long_summary.size.width) <= 760. && f32::from(panel.size.width) <= 760.,
        "long summary overflowed container: summary={long_summary:?}, panel={panel:?}");
    assert!(f32::from(long_summary.size.height) > short_h * 1.5,
        "expected long summary to wrap onto multiple lines: short={short_h}, long={long_summary:?}");
}

#[test]
fn parse_markdown_bakes_numbers_and_resolves_relative_images() {
    let demo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("demo.md");
    let src = std::fs::read_to_string(&demo_path).expect("read demo.md");
    let doc = parse_markdown_in(&src, demo_path.parent());

    let has_numbered_heading = doc.blocks.iter().any(|b| matches!(b, Block::Heading { number: Some(_), .. }));
    assert!(has_numbered_heading, "expected decimal heading numbering from demo.md frontmatter");
    let has_numbered_table = doc.blocks.iter().any(|b| matches!(b, Block::Table { number: Some(_), .. }));
    assert!(has_numbered_table, "expected numbered table caption in demo.md");
    let has_baked_bib = doc.blocks.iter().any(|b| matches!(b, Block::Div { attrs, .. } if attrs.classes.iter().any(|c| c == "bibliography-entries")));
    assert!(has_baked_bib, "expected baked bibliography-entries div in demo.md");

    let mut image_urls = Vec::new();
    for b in &doc.blocks {
        if let Block::Figure { body, .. } = b {
            for inner in body {
                if let Block::Paragraph { children, .. } = inner {
                    for inline in children {
                        if let Inline::Image { url, .. } = inline {
                            image_urls.push(url.clone());
                        }
                    }
                }
            }
        }
    }
    assert!(
        image_urls.iter().any(|u| Path::new(u).is_absolute() && u.ends_with("assets/rustymd.png") && Path::new(u).exists()),
        "expected resolved existing assets/rustymd.png path, got {image_urls:?}"
    );
}

#[gpui::test]
fn demo_file_renders_all_feature_blocks(cx: &mut TestAppContext) {
    cx.update(|cx| init_theme(false, cx));
    let demo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("demo.md");
    let window = cx.add_window(|_, cx| Viewer::from_path(&demo_path, cx));
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    let err = window.read_with(cx, |viewer, _| viewer.error().map(str::to_string)).expect("read viewer");
    assert!(err.is_none(), "unexpected error loading demo.md: {err:?}");

    for sel in [
        "doc-0/heading",
        "doc-0/paragraph",
        "doc-0/code",
        "doc-0/panel",
        "doc-0/list",
        "doc-0/quote",
        "doc-0/table",
        "doc-0/definitions",
        "doc-0/figure",
        "doc-0/div",
        "doc-0/footnotes",
    ] {
        assert!(cx.debug_bounds(sel).is_some(), "demo.md missing rendered {sel}");
    }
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
    assert_eq!(file_url_to_path("file:///Users/me/My%20Doc.md"), Some(PathBuf::from("/Users/me/My Doc.md")));
    assert_eq!(file_url_to_path("file://localhost/tmp/caf%C3%A9.md"), Some(PathBuf::from("/tmp/café.md")));
    assert_eq!(file_url_to_path("https://example.com/a.md"), None);
    assert_eq!(file_url_to_path("file://remote/a.md"), None);
}

#[gpui::test]
fn open_path_reuses_empty_window_then_opens_new_window(cx: &mut TestAppContext) {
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

#[gpui::test]
fn viewer_renders_ipynb_and_reports_invalid_ipynb(cx: &mut TestAppContext) {
    cx.update(|cx| init_theme(false, cx));
    let nb = r###"{
        "cells": [
            {"id": "m1", "cell_type": "markdown", "metadata": {},
             "source": "## Section\n\n![att](attachment:a.png)\n\n![rel](assets/rustymd.png)",
             "attachments": {"a.png": {"image/png": "iVBORw0KGgo="}}},
            {"id": "c1", "cell_type": "code", "metadata": {}, "source": "print(42)",
             "outputs": [{"output_type": "stream", "name": "stdout", "text": "42\n"}]},
            {"id": "p1", "cell_type": "code", "metadata": {"solveit_ai": true}, "source": "%%prompt\nHi",
             "outputs": [{"output_type": "display_data", "metadata": {},
                          "data": {"text/markdown": "Hello\n\n```json {.tool}\n{\"id\":\"t1\",\"name\":\"f\",\"args\":{},\"result\":\"ok\"}\n```"}}]}
        ],
        "metadata": {"kernelspec": {"language": "python"}}, "nbformat": 4, "nbformat_minor": 5
    }"###;
    let doc = parse_ipynb_in(nb, Some(Path::new(env!("CARGO_MANIFEST_DIR")))).expect("parse ipynb");
    let mut imgs = Vec::new();
    let _ = doc.clone().map_urls(&mut |u, is_img| { if is_img { imgs.push(u.to_string()); } Ok::<_, ()>(None) });
    assert!(imgs.iter().any(|u| u.starts_with("data:image/png;base64,")), "got {imgs:?}");
    assert!(imgs.iter().any(|u| Path::new(u).is_absolute() && u.ends_with("assets/rustymd.png") && Path::new(u).exists()), "got {imgs:?}");
    assert!(parse_ipynb_in("{not json", None).is_err() && parse_ipynb_in("{}", None).is_err());

    let dir = std::env::temp_dir().join(format!("rustymd-ipynb-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let (valid, broken) = (dir.join("sample.ipynb"), dir.join("broken.ipynb"));
    std::fs::write(&valid, nb).expect("write valid ipynb");
    std::fs::write(&broken, "{broken").expect("write invalid ipynb");

    let window = cx.add_window(|_, cx| Viewer::from_path(&valid, cx));
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();
    assert!(window.read_with(cx, |v, _| v.error().map(str::to_string)).expect("read viewer").is_none());
    for sel in ["doc-0/heading", "doc-0/code", "doc-0/div", "doc-0/panel", "doc-0/figure"] {
        assert!(cx.debug_bounds(sel).is_some(), "ipynb missing {sel}");
    }

    window.update(cx, |v, _, cx| { v.load_path(&broken); cx.notify(); }).expect("load broken ipynb");
    cx.run_until_parked();
    let err = window.read_with(cx, |v, _| v.error().map(str::to_string)).expect("read broken viewer");
    assert!(err.as_deref().is_some_and(|m| m.contains("broken.ipynb")), "got {err:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn clicking_anchors_footnotes_and_local_links_navigates(cx: &mut TestAppContext) {
    use gpui::{point, px};
    cx.update(|cx| init_theme(false, cx));
    let dir = std::env::temp_dir().join(format!("rustymd-anchors-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let (main_md, other_md) = (dir.join("main.md"), dir.join("other.md"));
    let filler = (0..40).map(|i| format!("Filler paragraph {i}.\n")).collect::<Vec<_>>().join("\n");
    let src = format!(
        "::: {{#p-ref}}\n[@sec-target]\n:::\n\n[^n1]\n\n::: {{#p-local}}\n[Other](./other.md)\n:::\n\n{filler}\n::: note\n## Target {{#sec-target}}\n:::\n\n[^n1]: Footnote body.\n"
    );
    std::fs::write(&main_md, src).expect("write main.md");
    std::fs::write(&other_md, "# Other\n").expect("write other.md");

    let window = cx.add_window(|_, cx| Viewer::from_path(&main_md, cx));
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    let scroll_y = |cx: &mut VisualTestContext| -> f32 {
        window.read_with(cx, |v, _| -f32::from(v.scroll_handle().offset().y)).unwrap()
    };
    let anchor = |cx: &mut VisualTestContext, id: &str| -> Bounds<Pixels> {
        window.read_with(cx, |v, _| v.anchors().get(id)).unwrap().unwrap_or_else(|| panic!("missing anchor {id}"))
    };
    assert_eq!(scroll_y(cx), 0.);

    // Click cross-reference link -> scrolls down to nested `#sec-target`.
    let b = anchor(cx, "p-ref");
    cx.simulate_click(b.origin + point(px(10.), b.size.height / 2.), Modifiers::default());
    cx.run_until_parked();
    assert!(scroll_y(cx) > 100., "expected scroll after #sec-target click, got {}", scroll_y(cx));

    // Reset to top, click footnote marker -> scrolls to footnote, then click backlink -> returns near top.
    window.update(cx, |v, w, _| { v.scroll_handle().set_offset(point(px(0.), px(0.))); w.refresh(); }).unwrap();
    cx.run_until_parked();
    let b = anchor(cx, "fnref-n1");
    cx.simulate_click(b.origin + point(px(8.), b.size.height / 2.), Modifiers::default());
    cx.run_until_parked();
    let fn_y = scroll_y(cx);
    assert!(fn_y > 100., "expected scroll after footnote click, got {fn_y}");

    let back = cx.debug_bounds("doc-0/footnotes/back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    cx.run_until_parked();
    assert!(scroll_y(cx) < fn_y / 2., "expected backlink scroll up from {fn_y}, got {}", scroll_y(cx));

    // Click relative local `.md` link -> opens `other.md` in a new window.
    let b = anchor(cx, "p-local");
    cx.simulate_click(b.origin + point(px(10.), b.size.height / 2.), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);
    let titles: Vec<String> = cx.windows().into_iter().filter_map(|w| w.downcast::<Viewer>()).map(|w| w.read_with(cx, |v, _| v.title().to_string()).unwrap()).collect();
    assert!(titles.iter().any(|t| t == "other.md"), "expected other.md window, got {titles:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn lifecycle_actions_work_with_and_without_windows(cx: &mut TestAppContext) {
    cx.update(init_app);
    assert!(cx.update(|cx| cx.get_menus().is_some_and(|m| !m.is_empty())));

    assert!(cx.update(|cx| cx.is_action_available(&Quit)));
    assert!(cx.update(|cx| cx.is_action_available(&OpenFile)));
    assert!(!cx.update(|cx| cx.is_action_available(&CloseWindow)));

    cx.update(|cx| open_viewer_window(None, cx));
    let window = cx.windows()[0];
    window.update(cx, |_, window, _| {
        window.activate_window();
        window.refresh();
    }).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    assert!(cx.update(|cx| cx.is_action_available(&CloseWindow)));

    cx.update(|cx| cx.dispatch_action(&CloseWindow));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0);
    assert!(cx.update(|cx| cx.is_action_available(&Quit)));
    assert!(cx.update(|cx| cx.is_action_available(&OpenFile)));
    assert!(!cx.update(|cx| cx.is_action_available(&CloseWindow)));
}
