use crate::reopen::Request;
use car_machine::json::{self, Map, Value};
use car_platform::{
    registry::{KEY_READ, Open, Registry, Root, TYPE_DWORD, Value as Stored},
    ui::{desktop, screen::Monitor},
};
use car_ui::theme::{Appearance, Design, SystemColours, TextSize, Theme};
use std::path::Path;

pub struct Preferences {
    pub theme: Theme,
    pub egg_day: Option<car_ui::theme::Day>,
    pub reduced: bool,
    pub text: TextSize,
}

pub(super) fn string<'a>(map: &'a Map, key: &str) -> Option<&'a str> {
    if let Value::Str(s) = map.get(key)? {
        s.as_str()
    } else {
        None
    }
}

fn stored(file: std::path::PathBuf) -> Map {
    if !file.metadata().is_ok_and(|m| m.len() <= 4 * 1024 * 1024) {
        return Map::new();
    }
    std::fs::read(file)
        .ok()
        .filter(|b| !b.starts_with(&[0xef, 0xbb, 0xbf]))
        .and_then(|bytes| json::from_slice(&bytes).ok())
        .and_then(|v| v.into_object().ok())
        .unwrap_or_default()
}

pub fn local_version(root: &Path, hero: &mut crate::hero::Hero) {
    let app = root.join("app");
    let manifest = stored(app.join(".codex-plugin/plugin.json"));
    let Some(version) = string(&manifest, "version").filter(|v| !v.is_empty()) else {
        return;
    };
    hero.version = crate::hero::release(version).to_owned();
}

impl Preferences {
    pub fn read(
        root: &Path,
        request: &Request,
        monitor: &Monitor,
        registry: &dyn Registry,
    ) -> Self {
        Self::from_map(
            &stored(root.join("config/settings.json")),
            request,
            monitor,
            registry,
        )
    }
    pub fn from_map(
        map: &Map,
        request: &Request,
        monitor: &Monitor,
        registry: &dyn Registry,
    ) -> Self {
        let contrast = desktop::contrast().map(
            |[
                window,
                window_text,
                window_frame,
                control,
                grey_text,
                highlight,
                highlight_text,
            ]| SystemColours {
                window,
                window_text,
                window_frame,
                control,
                grey_text,
                highlight,
                highlight_text,
            },
        );
        Self::resolve(map, request, monitor, registry, contrast)
    }
    pub(super) fn reduced(map: &Map) -> bool {
        map.get("reduce_motion") == Some(&Value::Bool(true))
            || string(map, "design") == Some("still")
    }
    fn resolve(
        map: &Map,
        r: &Request,
        m: &Monitor,
        reg: &dyn Registry,
        contrast: Option<SystemColours>,
    ) -> Self {
        let saved = string(map, "design");
        let reduced = Self::reduced(map);
        let theme = r.theme.as_deref().or_else(|| string(map, "theme"));
        let design = r
            .design
            .as_deref()
            .or(saved)
            .and_then(Design::named)
            .unwrap_or_default();
        let appearance = if let Some(colours) = contrast {
            Appearance::Contrast(colours)
        } else if theme == Some("dark")
            || (theme != Some("light")
                && matches!(
                    Open::read(
                        reg,
                        Root::CurrentUser,
                        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                        KEY_READ
                    )
                    .and_then(|k| k.query("AppsUseLightTheme")),
                    Ok((Stored::Int(0), TYPE_DWORD))
                ))
        {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        let (year, month, day) = desktop::today();
        let egg_day = car_ui::theme::Day::on(year, month, day);
        let text = TextSize::new(car_platform::registry_reads::text_size(reg) as f32)
            .fitting((m.dpi.dips(m.work.w), m.dpi.dips(m.work.h)), (816., 599.));
        Self {
            theme: Theme::new(
                appearance,
                if contrast.is_some() {
                    Design::Soft
                } else {
                    design
                },
                egg_day,
            ),
            egg_day,
            reduced,
            text,
        }
    }
}

#[test]
fn command_line_wins_and_still_keeps_reduced_motion() {
    use car_platform::{
        registry::FakeRegistry,
        ui::{Pixels, dpi::Dpi},
    };
    let screen = Pixels::new(0, 0, 1920, 1080);
    let m = Monitor {
        whole: screen,
        work: screen,
        dpi: Dpi::PLAIN,
        first: true,
    };
    let reg = FakeRegistry::new();
    let r = Request {
        theme: Some("dark".into()),
        design: Some("plain".into()),
        ..Request::default()
    };
    let map = json::from_str(r#"{"theme":"light","design":"still"}"#)
        .unwrap()
        .into_object()
        .unwrap();
    let p = Preferences::resolve(&map, &r, &m, &reg, None);
    assert_eq!(p.theme.appearance(), Appearance::Dark);
    assert_eq!(p.theme.design(), Design::Plain);
    assert!(p.reduced);
}
