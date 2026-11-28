use gpui::{FontStyle, FontWeight, HighlightStyle, Hsla, StrikethroughStyle, UnderlineStyle, px, rgb, rgba};
use lumis::{
    highlight::highlight_iter,
    languages::Language,
    themes::{self, Style as LumisStyle, Theme, UnderlineStyle as LumisUnderline},
};
use mdhtml2gpui::Highlighter;
use std::{ops::Range, rc::Rc};

const LIGHT_THEME: &str = "vscode_light";
const DARK_THEME: &str = "vscode_dark";

fn parse_hex_color(hex: &str) -> Option<Hsla> {
    let raw = hex.trim().strip_prefix('#')?;
    match raw.len() {
        6 => u32::from_str_radix(raw, 16).ok().map(|v| rgb(v).into()),
        8 => u32::from_str_radix(raw, 16).ok().map(|v| rgba(v).into()),
        _ => None,
    }
}

fn to_gpui_style(style: &LumisStyle, normal_bg: Option<&str>) -> Option<HighlightStyle> {
    let color = style.fg.as_deref().and_then(parse_hex_color);
    let background_color = style.bg.as_deref().filter(|b| Some(*b) != normal_bg).and_then(parse_hex_color);
    let font_weight = style.bold.then_some(FontWeight::BOLD);
    let font_style = style.italic.then_some(FontStyle::Italic);
    let underline = (style.text_decoration.underline != LumisUnderline::None).then(|| UnderlineStyle {
        thickness: px(1.),
        color: None,
        wavy: matches!(style.text_decoration.underline, LumisUnderline::Wavy),
    });
    let strikethrough = style.text_decoration.strikethrough.then(|| StrikethroughStyle { thickness: px(1.), color: None });
    if color.is_none()
        && background_color.is_none()
        && font_weight.is_none()
        && font_style.is_none()
        && underline.is_none()
        && strikethrough.is_none()
    {
        return None;
    }
    Some(HighlightStyle { color, background_color, font_weight, font_style, underline, strikethrough, ..Default::default() })
}

fn parse_language(lang: Option<&str>) -> Option<Language> {
    let name = lang?.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("text") || name.eq_ignore_ascii_case("plain") || name.eq_ignore_ascii_case("plaintext") {
        return None;
    }
    let language: Language = name.parse().ok()?;
    if matches!(language, Language::PlainText) {
        return None;
    }
    Some(language)
}

fn theme_for(dark: bool) -> Theme {
    themes::get(if dark { DARK_THEME } else { LIGHT_THEME }).expect("built-in lumis theme")
}

/// Highlights `code` for `lang` using the built-in VS Code light or dark theme.
/// Returns sorted, non-overlapping UTF-8 byte ranges suitable for `StyledText::with_highlights`.
pub fn highlight_with_theme(lang: Option<&str>, code: &str, theme: &Theme) -> Vec<(Range<usize>, HighlightStyle)> {
    let Some(language) = parse_language(lang) else {
        return Vec::new();
    };
    let normal_bg = theme.get_style("normal").and_then(|s| s.bg.as_deref());
    let host_md = matches!(language, Language::Markdown | Language::MarkdownInline);
    let md_raw_style = host_md.then(|| theme.get_style("markup.raw.block").and_then(|s| to_gpui_style(s, normal_bg))).flatten();
    let mut raw: Vec<(Range<usize>, HighlightStyle)> = Vec::new();

    let result = highlight_iter(code, language, Some(theme.clone()), |_, tok_lang, range, scope, style| -> Result<(), std::fmt::Error> {
        if range.is_empty() || range.end > code.len() || !code.is_char_boundary(range.start) || !code.is_char_boundary(range.end) {
            return Ok(());
        }
        let foreign = host_md && !matches!(tok_lang, Language::Markdown | Language::MarkdownInline);
        let gpui_style = if foreign {
            md_raw_style
        } else if scope.is_empty() {
            None
        } else {
            to_gpui_style(style, normal_bg)
        };
        if let Some(hl) = gpui_style {
            raw.push((range, hl));
        }
        Ok(())
    });

    if result.is_err() {
        return Vec::new();
    }

    raw.sort_by_key(|(r, _)| (r.start, r.end));
    let mut spans: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(raw.len());
    let mut cursor = 0usize;
    for (range, hl) in raw {
        let start = range.start.max(cursor);
        if start >= range.end {
            continue;
        }
        if let Some((last_range, last_hl)) = spans.last_mut()
            && last_range.end == start
            && *last_hl == hl
        {
            last_range.end = range.end;
        } else {
            spans.push((start..range.end, hl));
        }
        cursor = range.end;
    }
    spans
}

/// Convenience helper for highlighting `code` in light or dark mode.
pub fn highlight_code(lang: Option<&str>, code: &str, dark: bool) -> Vec<(Range<usize>, HighlightStyle)> {
    highlight_with_theme(lang, code, &theme_for(dark))
}

/// Builds an [`mdhtml2gpui::Highlighter`] callback backed by `lumis` for light or dark mode.
pub fn highlighter(dark: bool) -> Highlighter {
    let theme = theme_for(dark);
    Rc::new(move |lang, code, _| highlight_with_theme(lang, code, &theme))
}
