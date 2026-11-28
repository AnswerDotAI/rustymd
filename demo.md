---
title: RustyMD Feature Demo
number_headings: decimal
---

# RustyMD Feature Demo

This document exercises every feature `rustymd` renders through `mdhtml` and `mdhtml2gpui`: numbered sections (see [@sec-code] and [@sec-panels]), cross-references to [@tbl-features] and [@fig-icon], citations [@howard2020], and footnotes[^demo].

Paragraphs support *emphasis*, **strong text**, ~~strikethrough~~, `inline code`, ==highlighted text==, [links](https://github.com/AnswerDotAI/rustymd), H~2~O, x^2^, and hard line breaks.\
This second line follows a hard break.

## Syntax Highlighting {#sec-code}

Code fences highlight with `lumis` using the VS Code light and dark themes.

```rust
use std::path::Path;

/// Reads a Markdown file and reports its byte length.
pub fn count_bytes(path: &Path) -> std::io::Result<usize> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.len())
}
```

```python
from pathlib import Path

def greet(name: str, count: int = 1) -> list[str]:
    """Return greeting lines."""
    return [f"Hello, {name} (#{i + 1})" for i in range(count)]
```

```bash
#!/usr/bin/env bash
set -euo pipefail
for f in *.md; do
  echo "Viewing: $f"
done
```

```typescript
interface ViewerState {
  title: string;
  dark: boolean;
  openPanels: number;
}

export function formatTitle(s: ViewerState): string {
  return `${s.title} (${s.dark ? "dark" : "light"})`;
}
```

```json
{
  "name": "rustymd",
  "version": "0.1.0",
  "platforms": ["linux-x86_64", "linux-arm64", "macos-arm64"],
  "single_binary": true
}
```

```toml
[profile.dist]
inherits = "release"
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

```yaml
name: CI
on:
  push:
    branches: [main]
    tags: ["v*"]
```

````markdown
# Quoted Markdown Specimen

A nested fence inside a Markdown block stays styled as Markdown:

```python
print("quoted code stays plain markup.raw.block")
```
````

```diff
--- a/Cargo.toml
+++ b/Cargo.toml
-mdhtml2gpui = "0.1.0"
+mdhtml2gpui = "0.1.1"
```

```
Plain unlabelled code blocks render in monospace without colours.
```

## Details and Callouts {#sec-panels}

Click any disclosure summary (`▸` / `▾`) to expand or collapse its body.

::: details
### Closed details block (click to expand)

This body starts hidden because `::: details` defaults to closed.

```rust
let expanded = true;
```
:::

::: {.details open=""}
### Open details block (click to collapse)

This block starts open via `open=""`. Clicking its summary folds it away.
:::

::: details
An untitled `::: details` block falls back to the default **Details** summary label.
:::

::: {.callout-note collapse="true"}
### Collapsible note callout

Callouts with `collapse="true"` draw an accented left edge and fold on click.
:::

::: {.callout-tip collapse="false"}
### Collapsible tip (starts open)

Setting `collapse="false"` keeps the callout open initially while still allowing collapse.
:::

::: {.callout-warning}
### Fixed warning callout

Callouts without `collapse` stay open and do not toggle when clicked.
:::

:::: details
### Nested details example

Outer panel body.

::: details
#### Inner nested details

Nested panels keep independent open/closed state.
:::
::::

## Lists, Quotes, Tables, and Definitions {#sec-blocks}

1. First ordered item
2. Second ordered item with nested bullets:
   - Nested bullet one
   - Nested bullet two

- [x] Syntax highlighting with `lumis`
- [x] Collapsible `::: details` and callouts
- [ ] Table of contents sidebar

> A block quote with **strong emphasis** and `inline code`.

---

| Feature | Status | Notes |
|:--------|:------:|------:|
| Code highlighting | Done | 17 languages |
| Collapsible panels | Done | `::: details` |
| Relative images | Done | Resolved per file |
: Core rendering features verified by this demo. {#tbl-features}

GPUI
: GPU-accelerated Rust UI framework from Zed.

mdhtml2gpui
: Direct GPUI renderer for `mdhtml` documents.

## Figures, Bibliography, and Fallbacks {#sec-figures}

![RustyMD icon loaded from a relative path](assets/rustymd.png){#fig-icon}

Inline math \(e^{i\pi} + 1 = 0\) and display math currently render as muted monospace source:

\[
\int_0^1 x\,dx = \frac{1}{2}
\]

::: bibliography
Howard and Gugger {#howard2020 year=2020}
: Howard, J., and Gugger, S. (2020). *Deep Learning for Coders with fastai and PyTorch*.
:::

[^demo]: Footnotes are collected automatically at the end of the document.
