//! End-to-end apply + restore against the real Windows registry and taskbar.
//! CHANGES SETTINGS (then restores them) — marked #[ignore] so it only runs
//! where explicitly requested: the disposable CI VM
//! (`cargo test -p fristy-win -- --ignored`).

use fristy_core::apply::{apply, restore_windows_defaults};
use fristy_core::backup::Store;
use fristy_core::capability::detect;
use fristy_core::color::Color;
use fristy_core::plan::{plan, PlanOptions, RegData, EXPLORER_ACCENT, PERSONALIZE};
use fristy_core::platform::Platform;
use fristy_core::theme::{Material, Theme};
use std::sync::Arc;

fn snapshot(p: &dyn Platform) -> Vec<(String, Option<RegData>)> {
    [(PERSONALIZE, "ColorPrevalence"), (PERSONALIZE, "SystemUsesLightTheme"), (PERSONALIZE, "EnableTransparency"), (EXPLORER_ACCENT, "AccentPalette"), (EXPLORER_ACCENT, "AccentColorMenu"), (EXPLORER_ACCENT, "StartColorMenu")]
        .iter()
        .map(|(k, n)| (n.to_string(), p.reg_read(k, n).unwrap()))
        .collect()
}

#[test]
#[ignore]
fn taskbar_colour_applies_and_restores_exactly() {
    let dir = std::env::temp_dir().join("fristy-e2e");
    let _ = std::fs::create_dir_all(&dir);
    let pf = fristy_win::platform::WinPlatform::new(dir.clone(), Arc::new(|_, _| Ok(())));
    let store = Store::open_in_memory().unwrap();
    let before = snapshot(&pf);

    let mut t = Theme::default();
    t.taskbar.surface.background = Color::rgb(200, 20, 60);
    t.taskbar.surface.material = Material::Acrylic;
    t.taskbar.surface.corner_radius = 12;
    t.taskbar.style = fristy_core::theme::TaskbarStyle::Floating;
    t.taskbar.margin = 8;
    let caps = detect(fristy_win::version::windows_version(), true);
    let pl = plan(&t, &caps, &PlanOptions { allow_native_taskbar_effect: true, ..Default::default() });
    let rep = apply(&pf, &store, &t, &pl, None).expect("apply");
    println!("applied {} ops, {} originals captured", rep.executed, rep.originals_captured);

    assert_eq!(pf.reg_read(PERSONALIZE, "ColorPrevalence").unwrap(), Some(RegData::Dword(1)));
    assert_eq!(pf.reg_read(PERSONALIZE, "SystemUsesLightTheme").unwrap(), Some(RegData::Dword(0)));
    match pf.reg_read(EXPLORER_ACCENT, "AccentPalette").unwrap() {
        Some(RegData::Binary(b)) => assert_eq!(&b[12..15], &[200, 20, 60]),
        other => panic!("AccentPalette not written: {other:?}"),
    }
    assert!(fristy_win::taskbar::native_visible(), "Windows taskbar must stay visible");
    let region = fristy_win::taskbar::native_region_box();
    println!("floating/rounded region on the Windows taskbar: {region:?}");
    assert!(region.is_some(), "rounded/floating shape applied to the Windows taskbar");

    let r = restore_windows_defaults(&pf, &store).unwrap();
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(snapshot(&pf), before, "registry identical to the state before FRISTY");
    assert!(fristy_win::taskbar::native_visible());
    assert_eq!(fristy_win::taskbar::native_region_box(), None, "shape removed by restore");
}
