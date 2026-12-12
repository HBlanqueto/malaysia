use std::rc::Rc;

use bk::modifiers::ViewModifiers;
use bk::platform::RunError;
use bk::style::continuous_corner;
use bk::symbol::{Image, Symbol};
use bk::theme::{color, resolved};
use ctappearance::xdg;
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Direction, Gaps, Size};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::apps::{App as DesktopApp, FUSHI};
use crate::layer::{self, Followed, Strip, StripHandle};
use crate::localize::tr;
use crate::toplevels::Toplevel;

const ICON: f32 = 59.0;
const TILE: f32 = 63.0;
const HEIGHT: f32 = 79.0;
const EDGE_GAP: f32 = 6.0;
const END_PADDING: f32 = 8.0;
const RADIUS: f32 = 21.0;
const SEPARATOR_SLOT: f32 = 28.0;
const SEPARATOR_LENGTH: f32 = 51.0;
const DOT: f32 = 3.0;

pub fn run() -> Result<(), RunError> {
    let mut kept = malaysia_config::Dock::load().persistent_apps;
    kept.retain(|id| DesktopApp::find(id).is_some());
    let strip = Strip {
        namespace: "dock",
        anchor: Anchor::Bottom,
        size: size(kept.len()),
        exclusive_zone: (HEIGHT + EDGE_GAP) as i32,
        keyboard: KeyboardInteractivity::None,
        plate: Some((RADIUS as u32, HEIGHT as u32)),
    };
    layer::run(strip, |Followed { toplevels, .. }, strip| {
        AppComponent::new(Dock {
            kept,
            toplevels,
            strip,
        })
    })
}

fn size(apps: usize) -> (u32, u32) {
    let width = 2.0 * END_PADDING + (apps + 1) as f32 * TILE + SEPARATOR_SLOT;
    (width as u32, (HEIGHT + EDGE_GAP) as u32)
}

fn separator(apps: usize) -> [i32; 4] {
    let x = END_PADDING + apps as f32 * TILE + ((SEPARATOR_SLOT - 1.0) / 2.0).floor();
    let y = ((HEIGHT - SEPARATOR_LENGTH) / 2.0).floor();
    [x as i32, y as i32, 1, SEPARATOR_LENGTH as i32]
}

fn shown_apps<'a>(kept: &'a [String], running: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut apps: Vec<&str> = kept.iter().map(String::as_str).collect();
    for id in running {
        if !id.is_empty() && !apps.contains(&id) {
            apps.push(id);
        }
    }
    apps
}

struct Dock {
    kept: Vec<String>,
    toplevels: State<Vec<Toplevel>>,
    strip: StripHandle,
}

impl App for Dock {
    fn render(&self) -> impl IntoElement {
        let toplevels = self.toplevels.read();
        let running = toplevels.iter().map(|toplevel| toplevel.app_id.as_str());
        let apps = shown_apps(&self.kept, running);
        let strip = self.strip.clone();
        use_side_effect_with_deps(&apps.len(), move |apps| {
            strip.resize(size(*apps), &[separator(*apps)]);
        });
        let resolved = resolved();
        let palette = resolved.shell;
        let separator_fill = match resolved.reduce_transparency {
            true => ctdesign::Rgba::TRANSPARENT,
            false => palette.tile,
        };
        let tiles = apps.into_iter().map(|id| {
            AppTile {
                id: id.to_owned(),
                toplevels: self.toplevels,
                strip: self.strip.clone(),
            }
            .into_element()
        });
        rect()
            .a11y_role(AccessibilityRole::Toolbar)
            .width(Size::fill())
            .height(Size::px(HEIGHT))
            .padding(Gaps::new_symmetric(0.0, END_PADDING))
            .corner_radius(continuous_corner(RADIUS))
            .background(color(palette.dock))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .children(tiles)
            .child(
                rect()
                    .width(Size::px(SEPARATOR_SLOT))
                    .height(Size::fill())
                    .center()
                    .child(
                        rect()
                            .width(Size::px(1.0))
                            .height(Size::px(SEPARATOR_LENGTH))
                            .background(color(separator_fill)),
                    ),
            )
            .child(TrashTile)
    }
}

#[derive(PartialEq)]
struct AppTile {
    id: String,
    toplevels: State<Vec<Toplevel>>,
    strip: StripHandle,
}

impl Component for AppTile {
    fn render(&self) -> impl IntoElement {
        let (app, icon) = use_hook(|| {
            let app = DesktopApp::find(&self.id);
            let icon = app.as_ref().and_then(|app| {
                app.icon_document()
                    .map(Image::contents_of_file)
                    .or_else(|| app.icon().map(Image::data))
            });
            (Rc::new(app), icon)
        });
        let name = app
            .as_ref()
            .as_ref()
            .map_or(&self.id, |app| &app.name)
            .clone();
        let icon = match icon {
            Some(icon) => icon.size(ICON).app_icon(),
            None => Image::system(Symbol::QuestionMark).size(ICON / 2.0),
        };
        let running = self.id == FUSHI
            || self
                .toplevels
                .read()
                .iter()
                .any(|toplevel| toplevel.app_id == self.id);
        let (id, toplevels, seat) = (self.id.clone(), self.toplevels, self.strip.seat.clone());
        tile(name, icon, running).on_press(move |_| {
            let toplevels = toplevels.peek();
            let latest = toplevels
                .iter()
                .filter(|toplevel| toplevel.app_id == id)
                .max_by_key(|toplevel| toplevel.last_active);
            match (latest, app.as_ref()) {
                (Some(toplevel), _) => toplevel.activate(&seat),
                (None, Some(app)) => app.open(&[]),
                (None, None) => {}
            }
        })
    }

    fn render_key(&self) -> DiffKey {
        DiffKey::from(&self.id)
    }
}

#[derive(PartialEq)]
struct TrashTile;

impl Component for TrashTile {
    fn render(&self) -> impl IntoElement {
        let icon = Image::system(Symbol::Trash)
            .size(ICON / 2.0)
            .color(resolved().shell.text);
        tile(tr!("trash").to_owned(), icon, false).on_press(|_| {
            if let Some((fushi, data)) = DesktopApp::find(FUSHI).zip(xdg::data_home()) {
                fushi.open(&[data.join("Trash/files")]);
            }
        })
    }
}

fn tile(name: String, icon: Image, running: bool) -> Rect {
    let dot = rect()
        .width(Size::px(DOT))
        .height(Size::px(DOT))
        .corner_radius(DOT / 2.0);
    rect()
        .a11y_role(AccessibilityRole::Button)
        .a11y_alt(name.clone())
        .width(Size::px(TILE))
        .height(Size::fill())
        .cross_align(Alignment::Center)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(HEIGHT - 2.0 * DOT))
                .center()
                .child(icon),
        )
        .child(if running {
            dot.background(color(resolved().shell.text))
        } else {
            dot
        })
        .help(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_apps_keep_their_place_and_each_other_running_app_follows_once() {
        let kept = ["files".to_owned(), "terminal".to_owned()];
        let running = ["mail", "terminal", "", "mail"];
        assert_eq!(
            shown_apps(&kept, running.into_iter()),
            ["files", "terminal", "mail"]
        );
    }
}
