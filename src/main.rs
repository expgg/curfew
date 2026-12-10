#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod ipc;
mod power;
mod timer;
mod tray;

use std::path::PathBuf;

use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon, WindowBuilder},
};
use wry::{WebContext, WebViewBuilder};

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowBuilderExtWindows;

use ipc::{IpcCommand, UserEvent};
use timer::TimerController;
use tray::TrayHandle;

const WINDOW_TITLE: &str = "CURFEW // S-01";
const WINDOW_WIDTH: f64 = 560.0;
const WINDOW_HEIGHT: f64 = 380.0;

fn webview_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Curfew").join("WebView2");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn build_window_icon() -> Option<Icon> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for ty in 0..SIZE {
        for x in 0..SIZE {
            let dx = if x < 5 { 5 - x } else if x >= SIZE - 5 { x - (SIZE - 6) } else { 0 };
            let dy = if ty < 5 { 5 - ty } else if ty >= SIZE - 5 { ty - (SIZE - 6) } else { 0 };
            let dist = dx * dx + dy * dy;
            if dist > 28 {
                continue;
            }
            let is_border = x == 0 || x == SIZE - 1 || ty == 0 || ty == SIZE - 1 || dist >= 21;
            let in_card = (5..=26).contains(&x) && (6..=25).contains(&ty);
            let is_split = (15..=16).contains(&ty) && (5..=26).contains(&x);
            let is_led = (23..=25).contains(&x) && (3..=4).contains(&ty);
            let is_glyph = (10..=21).contains(&x)
                && (9..=22).contains(&ty)
                && !((13..=18).contains(&x) && (12..=19).contains(&ty))
                && !is_split;

            let (r, g, b, a) = if is_border {
                (0x40, 0x3b, 0x35, 0xff)
            } else if is_led {
                (0xf0, 0x4e, 0x1c, 0xff)
            } else if is_split {
                (0x09, 0x08, 0x07, 0xff)
            } else if is_glyph {
                (0xf5, 0xef, 0xe4, 0xff)
            } else if in_card {
                if ty < 15 { (0x2e, 0x2a, 0x26, 0xff) } else { (0x21, 0x1e, 0x1b, 0xff) }
            } else {
                (0x18, 0x16, 0x14, 0xff)
            };

            let idx = (ty * SIZE + x) * 4;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = a;
        }
    }
    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).ok()
}

fn format_hms(total: u64) -> String {
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn main() -> wry::Result<()> {
    let dry_run = std::env::args().any(|a| a == "--dry-run")
        || std::env::var("CURFEW_DRY_RUN").is_ok_and(|v| v == "1");

    let Some(_instance_guard) = power::acquire_single_instance(WINDOW_TITLE) else {
        return Ok(());
    };

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut win_builder = WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_window_icon(build_window_icon());

    #[cfg(target_os = "windows")]
    {
        win_builder = win_builder.with_undecorated_shadow(false);
    }

    let window = win_builder.build(&event_loop).expect("failed to create window");

    // Center window on primary monitor
    if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let scale = monitor.scale_factor();
        let mon_size = monitor.size().to_logical::<f64>(scale);
        let mon_pos = monitor.position().to_logical::<f64>(scale);
        let x = mon_pos.x + (mon_size.width - WINDOW_WIDTH) / 2.0;
        let y = mon_pos.y + (mon_size.height - WINDOW_HEIGHT) / 2.0;
        window.set_outer_position(LogicalPosition::new(x, y));
    }

    let mut web_context = WebContext::new(Some(webview_data_dir()));
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_transparent(true)
        .with_accept_first_mouse(true)
        .with_custom_protocol("app".into(), |_id, req| assets::handle_protocol(req))
        .with_url("app://localhost/index.html")
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(req.body().to_string()));
        })
        .build(&window)?;

    let timer = TimerController::new(proxy.clone(), dry_run);
    let tray = TrayHandle::spawn(proxy);

    let mut webview = Some(webview);
    let mut tray = Some(tray);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if timer.is_active() {
                    window.set_visible(false);
                } else {
                    let _ = webview.take();
                    let _ = tray.take();
                    *control_flow = ControlFlow::Exit;
                }
            }

            Event::UserEvent(user_event) => match user_event {
                UserEvent::Ipc(raw) => {
                    if let Some(cmd) = IpcCommand::parse(&raw) {
                        match cmd {
                            IpcCommand::Arm { seconds } => {
                                timer.arm(seconds);
                                if let Some(t) = &tray {
                                    t.update_tooltip(&format!("CURFEW // {} remaining", format_hms(seconds)));
                                }
                            }
                            IpcCommand::Pause { remaining } => {
                                timer.pause(remaining);
                                if let Some(t) = &tray {
                                    t.update_tooltip(&format!("CURFEW // PAUSED ({})", format_hms(remaining)));
                                }
                            }
                            IpcCommand::Abort => {
                                timer.abort();
                                if let Some(t) = &tray {
                                    t.update_tooltip("CURFEW // STANDBY");
                                }
                            }
                            IpcCommand::ExecuteShutdown => {
                                timer.trigger_now();
                                if let Some(t) = &tray {
                                    t.update_tooltip("CURFEW // SHUTDOWN DISPATCHED");
                                }
                            }
                            IpcCommand::Minimize => {
                                window.set_minimized(true);
                            }
                            IpcCommand::Close => {
                                if timer.is_active() {
                                    window.set_visible(false);
                                } else {
                                    let _ = webview.take();
                                    let _ = tray.take();
                                    *control_flow = ControlFlow::Exit;
                                }
                            }
                            IpcCommand::DragWindow => {
                                let _ = window.drag_window();
                            }
                            IpcCommand::SetAlwaysOnTop { pinned } => {
                                window.set_always_on_top(pinned);
                            }
                        }
                    }
                }

                UserEvent::TickRemaining(rem) => {
                    if let Some(t) = &tray {
                        t.update_tooltip(&format!("CURFEW // {} remaining", format_hms(rem)));
                    }
                }

                UserEvent::RestoreForWarning(rem) => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                    if let Some(t) = &tray {
                        t.update_tooltip(&format!("CURFEW // WARNING {}s!", rem));
                    }
                    if let Some(wv) = &webview {
                        let _ = wv.evaluate_script(&format!(
                            "window.Curfew && window.Curfew.syncFromNative({{ type: 'sync', remaining: {rem} }});"
                        ));
                    }
                }

                UserEvent::ShutdownTriggered => {
                    if let Some(t) = &tray {
                        t.update_tooltip("CURFEW // SHUTDOWN DISPATCHED");
                    }
                    if let Some(wv) = &webview {
                        let _ = wv.evaluate_script(
                            "window.Curfew && window.Curfew.syncFromNative({ type: 'triggered' });",
                        );
                    }
                }

                UserEvent::ShowWindow => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                }

                UserEvent::TrayAddTenMin => {
                    if let Some(next_rem) = timer.add_seconds(600) {
                        if let Some(t) = &tray {
                            t.update_tooltip(&format!("CURFEW // {} remaining", format_hms(next_rem)));
                        }
                        if let Some(wv) = &webview {
                            let _ = wv.evaluate_script(&format!(
                                "window.Curfew && window.Curfew.syncFromNative({{ type: 'sync', remaining: {next_rem} }});"
                            ));
                        }
                    }
                }

                UserEvent::TrayAbort => {
                    timer.abort();
                    if let Some(t) = &tray {
                        t.update_tooltip("CURFEW // STANDBY");
                    }
                    if let Some(wv) = &webview {
                        let _ = wv.evaluate_script(
                            "window.Curfew && window.Curfew.syncFromNative({ type: 'abort' });",
                        );
                    }
                }

                UserEvent::Quit => {
                    timer.abort();
                    let _ = webview.take();
                    let _ = tray.take();
                    *control_flow = ControlFlow::Exit;
                }
            },

            _ => (),
        }
    });
}
