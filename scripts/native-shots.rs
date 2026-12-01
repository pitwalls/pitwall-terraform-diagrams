//! Temporary isolated publication captures for an external extension.
#![cfg(target_os = "macos")]
use gpui::{px, size, AnyWindowHandle, AppContext, Entity, HeadlessAppContext};
use pitwall_core::testing::TempDir;
use pitwall_tile_host::ui;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
#[test]
#[ignore]
fn terraform_publication_shots() {
    let source = PathBuf::from(std::env::var("TERRAFORM_EXTENSION_SOURCE").unwrap());
    let out = PathBuf::from(std::env::var("TERRAFORM_EXTENSION_SHOTS").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let temp = TempDir::new("terraform-publication-shots");
    let root = temp.path().join("data");
    let ext = root.join("extensions/terraform-diagrams");
    std::fs::create_dir_all(&ext).unwrap();
    for file in [
        "extension.json",
        "tile.wasm",
        "input.schema.json",
        "README.md",
        "LICENSE",
    ] {
        std::fs::copy(source.join(file), ext.join(file)).unwrap();
    }
    let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(crate::kit::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.allow_parking();
    cx.update(|cx| {
        cx.set_global(crate::theme::Theme::dark());
        crate::kit::init(cx);
        crate::ui_state::init(None, cx);
        crate::extensions::init(Some(root.clone()), cx);
        crate::extensions::catalog::set_bundle(None, cx);
        cx.set_global(super::DataDir(root.clone()));
        crate::ui_state::update(cx, |u| {
            *u = std::mem::take(u).set_extension("terraform-diagrams", true)
        });
    });
    let holder = std::rc::Rc::new(std::cell::RefCell::new(None));
    let save = holder.clone();
    let win = cx
        .open_window(size(px(1200.), px(800.)), move |_, cx| {
            let v = crate::main_screen::view_tile::view("terraform-diagrams/main", cx);
            *save.borrow_mut() = Some(v.clone());
            cx.new(|_| super::tests::Shell(v.into(), true))
        })
        .unwrap();
    let v: Entity<crate::main_screen::view_tile::ViewTile> = holder.borrow().clone().unwrap();
    let w: AnyWindowHandle = win.into();
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        cx.run_until_parked();
        if cx.update(|cx| v.read(cx).tile().is_some()) {
            break;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
    let tile = cx.update(|cx| v.read(cx).tile().cloned()).unwrap();
    loop {
        cx.run_until_parked();
        let ready = cx.update(|cx| {
            tile.read(cx)
                .texts()
                .iter()
                .any(|s| s.contains("Terraform"))
        });
        if ready {
            break;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(cx.update(|cx| tile.read(cx).click(
        "empty",
        ui::MouseButton::Left,
        ui::Modifiers::empty(),
        1,
        ui::Point { x: 1., y: 1. },
        cx
    )));
    loop {
        cx.run_until_parked();
        let ready = cx.update(|cx| tile.read(cx).canvas_texts().iter().any(|s| s == "Replace"));
        if ready {
            break;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
    for details in [false, true] {
        if details {
            // The sample's subnet has outgoing and multiple incoming links,
            // exercising both highlight styles amid compound module edges.
            assert!(cx.update(|cx| tile.read(cx).click_region("body/diagram", "resource-5", cx)));
            loop {
                cx.run_until_parked();
                if cx.update(|cx| tile.read(cx).texts().iter().any(|s| s == "Required by")) {
                    break;
                }
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(cx.update(|cx| tile.read(cx).texts().iter().any(|s| s == "app")));
            assert!(cx.update(|cx| tile.read(cx).press_key("f", cx)));
        }
        for (theme, light) in [("dark", false), ("light", true)] {
            cx.update(|cx| {
                cx.set_global(if light {
                    crate::theme::Theme::light()
                } else {
                    crate::theme::Theme::dark()
                })
            });
            for _ in 0..5 {
                cx.run_until_parked();
                let _ = cx.update_window(w, |_, window, _| window.refresh());
                std::thread::sleep(Duration::from_millis(30));
            }
            let image = cx.capture_screenshot(w).unwrap();
            let (width, height) = image.dimensions();
            let background = image.get_pixel(width / 2, height / 2);
            let mut drawn = 0;
            for y in height / 3..height * 9 / 10 {
                for x in 40..width - 40 {
                    if image.get_pixel(x, y) != background {
                        drawn += 1;
                    }
                }
            }
            assert!(drawn>2500,"the central canvas must contain visible geometry; a collapsed canvas is not a passing capture");
            image
                .save(out.join(format!(
                    "{}-{theme}.png",
                    if details { "details" } else { "diagram" }
                )))
                .unwrap();
        }
    }
}
