use gpui::AsyncApp;
use rustymd::{bind_keys, file_url_to_path, open_path, open_viewer_window};
use std::{cell::RefCell, env, path::PathBuf, rc::Rc};

#[derive(Default)]
struct LaunchState {
    app: Option<AsyncApp>,
    pending: Vec<PathBuf>,
}

fn main() {
    let mut cli_paths: Vec<PathBuf> = env::args_os()
        .skip(1)
        .filter(|a| !a.to_str().is_some_and(|s| s.starts_with("-psn_")))
        .map(PathBuf::from)
        .collect();
    let state = Rc::new(RefCell::new(LaunchState::default()));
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

    app.run(move |cx| {
        bind_keys(cx);
        let pending = {
            let mut s = state.borrow_mut();
            s.app = Some(cx.to_async());
            std::mem::take(&mut s.pending)
        };
        cli_paths.extend(pending);
        if cli_paths.is_empty() {
            open_viewer_window(None, cx);
        } else {
            for path in &cli_paths {
                open_viewer_window(Some(path), cx);
            }
        }
        cx.activate(true);
    });
}
