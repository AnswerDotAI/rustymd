use gpui::{App, AsyncApp};
use rustymd::{ThemeMode, bind_keys, file_url_to_path, open_path, open_viewer_window};
use std::{cell::RefCell, env, path::PathBuf, rc::Rc};

#[derive(Default)]
struct LaunchState {
    app: Option<AsyncApp>,
    pending: Vec<PathBuf>,
}

fn parse_args() -> (ThemeMode, Vec<PathBuf>) {
    let mut mode = ThemeMode::System;
    let mut paths = Vec::new();
    for arg in env::args_os().skip(1) {
        if let Some(s) = arg.to_str() {
            if s.starts_with("-psn_") {
                continue;
            }
            match s {
                "--dark" => {
                    mode = ThemeMode::Dark;
                    continue;
                }
                "--light" => {
                    mode = ThemeMode::Light;
                    continue;
                }
                _ => {}
            }
        }
        paths.push(PathBuf::from(arg));
    }
    (mode, paths)
}

fn start_app(mode: ThemeMode, mut paths: Vec<PathBuf>, state: Rc<RefCell<LaunchState>>, cx: &mut App) {
    cx.set_global(mode);
    bind_keys(cx);
    let pending = {
        let mut s = state.borrow_mut();
        s.app = Some(cx.to_async());
        std::mem::take(&mut s.pending)
    };
    paths.extend(pending);
    if paths.is_empty() {
        open_viewer_window(None, cx);
    } else {
        for path in &paths {
            open_viewer_window(Some(path), cx);
        }
    }
    cx.activate(true);
}

#[cfg(feature = "gdp")]
fn serve_gdp(start: impl FnOnce(&mut App) + 'static) {
    use gpui::{point, px};
    use rustymd::{Viewer, init_theme};
    use serde_json::{Value, json};

    fastgpui::Server::new(start)
        .command("state", "Viewer title, error, empty flag, and vertical scroll metrics", &[], |window, cx, _| {
            let view = window.root::<Viewer>().flatten().ok_or("window is not a Viewer")?;
            let v = view.read(cx);
            let offset = v.scroll_handle().offset();
            let max = v.scroll_handle().max_offset();
            Ok(json!({
                "title": v.title(),
                "error": v.error(),
                "empty": v.is_empty(),
                "scroll_y": -f32::from(offset.y),
                "max_scroll_y": f32::from(max.y),
            }))
        })
        .command("scroll_to", "Scrolls the viewer vertically to `y` pixels from the top", &["y"], |window, cx, req| {
            let y = req["y"].as_f64().ok_or("needs numeric `y`")? as f32;
            let view = window.root::<Viewer>().flatten().ok_or("window is not a Viewer")?;
            view.read(cx).scroll_handle().set_offset(point(px(0.), px(-y.max(0.))));
            window.refresh();
            Ok(Value::Null)
        })
        .command("set_dark", "Switches the viewer theme to dark (`true`) or light (`false`)", &["dark"], |window, cx, req| {
            let dark = req["dark"].as_bool().ok_or("needs boolean `dark`")?;
            cx.set_global(if dark { ThemeMode::Dark } else { ThemeMode::Light });
            init_theme(dark, cx);
            window.refresh();
            Ok(Value::Null)
        })
        .serve();
}

fn main() {
    let (mode, cli_paths) = parse_args();
    let state = Rc::new(RefCell::new(LaunchState::default()));

    #[cfg(feature = "gdp")]
    if fastgpui::requested() {
        let gdp_state = state.clone();
        serve_gdp(move |cx| start_app(mode, cli_paths, gdp_state, cx));
        return;
    }

    let app = gpui_platform::application();

    let url_state = state.clone();
    app.on_open_urls(move |urls| {
        let paths: Vec<PathBuf> = urls.iter().filter_map(|u| file_url_to_path(u)).collect();
        if paths.is_empty() {
            return;
        }
        let async_app = {
            let mut s = url_state.borrow_mut();
            if let Some(app) = s.app.clone() {
                Some(app)
            } else {
                s.pending.extend(paths.clone());
                None
            }
        };
        if let Some(async_app) = async_app {
            async_app.update(|cx| {
                for path in paths {
                    open_path(&path, cx);
                }
            });
        }
    });

    app.on_reopen(|cx| {
        if cx.windows().is_empty() {
            open_viewer_window(None, cx);
        }
    });

    app.run(move |cx| start_app(mode, cli_paths, state, cx));
}
