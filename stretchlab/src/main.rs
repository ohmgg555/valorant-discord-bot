//! StretchLab - true-stretched resolution and refresh-rate manager.
//!
//! Single binary, no installer, no runtime. The window is undecorated and
//! transparent so the app owns its own chrome; everything else is in `app.rs`.

// Release builds have no console window; debug builds keep it for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod app;
mod config;
mod i18n;
mod sys;
mod theme;
mod ui;

use eframe::egui;

const WIN_W: f32 = 1010.0;
const WIN_H: f32 = 686.0;

fn main() -> eframe::Result {
    // Preferred: a transparent, undecorated window with 4x MSAA. Some drivers
    // (software GL, remote sessions, a few laptop iGPU configurations) have no
    // such framebuffer config and the GL context creation fails outright, so
    // the plain config is tried before giving up.
    match run(Chrome::Fancy) {
        Err(err) => {
            eprintln!("StretchLab: preferred GL config unavailable ({err}); retrying plain");
            run(Chrome::Plain)
        }
        ok => ok,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Chrome {
    /// Transparent window, rounded corners, multisampled paths.
    Fancy,
    /// Opaque window, square corners, no multisampling.
    Plain,
}

fn run(chrome: Chrome) -> eframe::Result {
    let transparent = chrome == Chrome::Fancy;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("StretchLab")
            .with_inner_size([WIN_W, WIN_H])
            .with_min_inner_size([920.0, 620.0])
            .with_decorations(false)
            .with_transparent(transparent)
            .with_resizable(true)
            .with_drag_and_drop(false)
            .with_icon(icon()),
        centered: true,
        // The figure, rings and icons are all hand-drawn paths, and they are the
        // first thing to look cheap when aliased.
        multisampling: if transparent { 4 } else { 0 },
        depth_buffer: 0,
        stencil_buffer: 0,
        // Smooths the large dark gradients, which otherwise band on 8-bit panels.
        dithering: true,
        persist_window: true,
        ..Default::default()
    };

    eframe::run_native(
        "StretchLab",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, transparent)))),
    )
}

/// Taskbar icon, drawn in code: a red rounded tile with the stretch arrows, so
/// the binary needs no image file or icon compiler.
fn icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    let put = |buf: &mut [u8], x: usize, y: usize, c: [u8; 4]| {
        let i = (y * S + x) * 4;
        buf[i..i + 4].copy_from_slice(&c);
    };
    for y in 0..S {
        for x in 0..S {
            // Rounded square mask.
            let (fx, fy) = (x as f32, y as f32);
            let r = 12.0;
            let dx = (r - fx).max(fx - (S as f32 - 1.0 - r)).max(0.0);
            let dy = (r - fy).max(fy - (S as f32 - 1.0 - r)).max(0.0);
            let inside = (dx * dx + dy * dy).sqrt() <= r;
            if !inside {
                continue;
            }
            // Vertical red gradient.
            let t = fy / S as f32;
            let c = [
                (255.0 - 40.0 * t) as u8,
                (70.0 - 30.0 * t) as u8,
                (85.0 - 20.0 * t) as u8,
                255,
            ];
            put(&mut rgba, x, y, c);
        }
    }
    // Two arrows pointing out from the middle.
    let mid = S / 2;
    for x in 10..54 {
        for t in 0..3 {
            put(&mut rgba, x, mid - 1 + t, [255, 255, 255, 255]);
        }
    }
    for i in 0..10 {
        for t in 0..3 {
            put(&mut rgba, 10 + i, mid - 1 + t - i, [255, 255, 255, 255]);
            put(&mut rgba, 10 + i, mid - 1 + t + i, [255, 255, 255, 255]);
            put(&mut rgba, 53 - i, mid - 1 + t - i, [255, 255, 255, 255]);
            put(&mut rgba, 53 - i, mid - 1 + t + i, [255, 255, 255, 255]);
        }
    }

    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}
