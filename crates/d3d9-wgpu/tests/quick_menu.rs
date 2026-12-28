use d3d9_wgpu::frame_rate::panel;
use std::fs;

fn press(i: usize) {
    for down in [true, false] {
        let mut b = [false; 10];
        b[i] = down;
        panel::pad(b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9]);
    }
}

// One process per language on startup. All files belong to the test.
#[test]
fn quick_menu() {
    if let Ok(start) = std::env::var("QUICK_MENU_FIXTURE") {
        let root = std::env::temp_dir().join(format!("nv-panel-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        std::env::set_var("NV_SETTINGS_DIR", &root);
        let lang = root.join("menu-language.txt");
        let debug = root.join("debug.txt");
        let custom = "Modo dios on/off | tgm\nMi etiqueta | tcl\n";
        if start != "new" {
            fs::write(&lang, &start).unwrap();
            fs::write(&debug, custom).unwrap();
        }
        panel::chord(true);
        panel::chord(false);
        assert!(panel::open());
        assert_eq!(panel::text().contains("Quick profile"), start == "en");
        press(0); // Up from profile wraps to the language row.
        assert!(panel::text().contains("> Idioma / Language"));
        if start != "en" {
            press(3);
        }
        assert!(panel::text().contains("English"));
        assert!(panel::text().contains("Immediate"));
        assert_eq!(fs::read_to_string(&lang).unwrap().trim(), "en");
        press(1);
        assert!(panel::text().contains("Quick profile"));
        assert!(panel::text().contains("Full profile on restart"));
        // Check each graphics row without applying any of the settings.
        for _ in 0..23 {
            let page = panel::text();
            assert!(!page.contains("Sin definir"));
            assert!(!page.contains("Personalizado"));
            assert_eq!(page.lines().filter(|line| line.starts_with('>')).count(), 1);
            press(1);
        }
        press(7);
        assert!(panel::text().contains("Test mode"));
        press(7);
        assert!(panel::text().contains("Mods disabled"));
        press(7);
        assert!(panel::text().contains("A run"));
        if start != "new" {
            assert!(panel::text().contains("God mode on/off"));
            assert!(panel::text().contains("Mi etiqueta"));
            assert_eq!(fs::read_to_string(&debug).unwrap(), custom);
        }
        press(0);
        assert!(panel::text().contains("> Discover all locations"));
        assert!(panel::debug_take().is_empty());
        press(4);
        assert_eq!(panel::debug_take(), ["tmm 1 1 0"]);
        panel::debug_said("tmm 1 1 0: hecho".into());
        assert!(panel::text().contains("tmm 1 1 0: done"));
        press(7);
        press(0);
        press(2);
        assert!(panel::text().contains("Espanol"));
        assert_eq!(fs::read_to_string(&lang).unwrap().trim(), "es");
        press(6);
        assert!(panel::text().contains("> Descubrir todo el mapa"));
        press(5);
        assert!(!panel::open());
        assert!(panel::take_live().is_empty());
        for file in [
            "settings.ini",
            "Fallout-switch.ini",
            "FalloutPrefs-switch.ini",
        ] {
            assert!(!root.join(file).exists());
        }
        if start == "new" {
            check_ambient_strength();
        }
        fs::remove_dir_all(root).unwrap();
        return;
    }
    for start in ["new", "en", "invalid"] {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("QUICK_MENU_FIXTURE", start)
            .args(["--exact", "quick_menu"])
            .status()
            .unwrap();
        assert!(status.success(), "{start}");
    }
}

// Continue from the closed Debug tab. The graphics cursor is on Language.
fn check_ambient_strength() {
    use d3d9_wgpu::scene_light::{self as light, Parts};

    light::set_strength(0.85);
    light::allow_switch(Parts::default());
    panel::chord(true);
    panel::chord(false);
    press(7);
    for _ in 0..9 {
        press(1);
    }
    assert!(panel::text().contains("> Oclusion ambiental nv-rs"));
    assert!(panel::text().contains("En el proximo cuadro"));
    press(3); // Unset -> OFF.
    press(3); // 0.5.
    assert_eq!(light::strength(), 0.85);
    assert!(!light::enabled());
    assert!(light::switch_due().unwrap().ambient_occlusion);
    assert_eq!(light::strength(), 0.5);
    press(3); // 0.7, without switching the pass off and on.
    assert_eq!(light::switch_due(), None);
    assert_eq!(light::strength(), 0.7);
    press(3); // 1.0.
    press(1);
    press(2); // Also turn shadows on before the same Present.
    assert_eq!(light::strength(), 0.7);
    assert!(light::switch_due().unwrap().sun_shadows);
    assert_eq!(light::strength(), 1.0);
    press(0);
    press(3); // OFF.
    assert!(!light::switch_due().unwrap().ambient_occlusion);
    press(3);
    press(3); // 0.5 then 0.7 within one frame.
    assert!(light::switch_due().unwrap().ambient_occlusion);
    assert_eq!(light::strength(), 0.7);
    light::set_strength(0.9);
    assert_eq!(light::switch_due(), None);
    assert_eq!(light::strength(), 0.9, "no stale request");
}
