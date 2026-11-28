use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};
use mdhtml::{Block, Inline};
use rustymd::{
    Viewer, file_url_to_path, highlight::highlight_code, init_theme, open_path, open_viewer_window,
    parse_markdown_in,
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
