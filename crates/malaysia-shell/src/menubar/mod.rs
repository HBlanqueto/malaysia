mod bus;
mod focus;
mod items;
mod window;

use std::time::Duration;

use bk::menu::{MenuItem, pop_up};
use bk::platform::{RunError, Timers};
use bk::style::text;
use bk::symbol::{Image, Symbol};
use bk::theme::{color, resolved};
use ctdesign::{
    BODY, Font, HEADLINE, MENUBAR_HEIGHT, MENUBAR_ITEM_PADDING_X, MENUBAR_MENU_GAP, Rgba,
};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Size};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::apps::App as DesktopApp;
use crate::layer::{self, Followed, Strip};
use crate::localize::tr;
use bus::{Request, use_app_menus};
pub use focus::MenuAddress;
use items::AppMenu;
use limitless::client::arrange::limitless_arrange_v1::limitless_arrange_v1::LimitlessArrangeV1;

const SYSTEM_SYMBOL: Symbol = Symbol::DesktopComputer;
const CLOCK_TICK: Duration = Duration::from_secs(1);
const ITEM_PADDING: Gaps = Gaps::new_symmetric(0.0, MENUBAR_ITEM_PADDING_X);

pub fn run() -> Result<(), RunError> {
    let strip = Strip {
        namespace: "menubar",
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, MENUBAR_HEIGHT as u32),
        exclusive_zone: MENUBAR_HEIGHT,
        keyboard: KeyboardInteractivity::OnDemand,
        plate: None,
    };
    layer::run(strip, |followed, strip| {
        AppComponent::new(Bar(followed, strip.arrange))
    })
}

struct Bar(Followed, Option<LimitlessArrangeV1>);

impl Bar {
    fn active_app(&self) -> Option<String> {
        let toplevels = self.0.toplevels.read();
        let id = toplevels
            .iter()
            .find(|toplevel| toplevel.active && !toplevel.app_id.is_empty())
            .map(|toplevel| &toplevel.app_id)?;
        Some(DesktopApp::find(id).map_or_else(|| id.clone(), |app| app.name))
    }
}

impl App for Bar {
    fn render(&self) -> impl IntoElement {
        let (shown, requests) = use_app_menus(self.0.menu);
        let shown = shown.read().clone();
        let address = self.0.menu.read().clone();
        let current = shown.address == address.or_fushi();
        let menus = window::with_window_menu(match self.active_app() {
            Some(name) if address.service.is_empty() => titled(name, Vec::new()),
            Some(name) if current => titled(name, shown.menus),
            _ => shown.menus,
        });
        let arrange = self.1.clone();
        let clock = use_clock();
        let palette = resolved().shell;
        let (fill, ink) = if *self.0.over_full_screen.read() {
            (palette.full_screen_bar, palette.full_screen_text)
        } else {
            (palette.bar, palette.text)
        };
        let choose = Callback::new(move |id: String| {
            if let Ok(id) = id.parse() {
                let _ = requests.unbounded_send(Request::Click(shown.address.clone(), id));
            } else if let Some((arrange, layout)) = arrange.as_ref().zip(window::arrangement(&id)) {
                arrange.arrange(layout);
            }
        });
        let titles = menus.into_iter().enumerate().map(|(index, menu)| {
            let face = if index == 0 { HEADLINE } else { BODY };
            Title {
                heading: Heading::Text(menu.title, face),
                items: menu.items,
                on_choose: choose.clone(),
                ink,
            }
            .into_element()
        });
        let time = (*clock.read())
            .map(|(hour, minute)| format!("{hour:02}:{minute:02}"))
            .unwrap_or_default();
        rect()
            .a11y_role(AccessibilityRole::MenuBar)
            .width(Size::fill())
            .height(Size::px(MENUBAR_HEIGHT as f32))
            .background(color(fill))
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .child(Title {
                heading: Heading::System,
                items: system_items(),
                on_choose: Callback::new(|_| {}),
                ink,
            })
            .children(titles)
            .child(rect().width(Size::flex(1.0)))
            .child(rect().padding(ITEM_PADDING).child(text(time, BODY, ink)))
    }
}

fn titled(name: String, mut menus: Vec<AppMenu>) -> Vec<AppMenu> {
    if menus.first().is_none_or(|first| first.title != name) {
        let items = Vec::new();
        menus.insert(0, AppMenu { title: name, items });
    }
    menus
}

fn use_clock() -> State<Option<(u32, u32)>> {
    let clock = use_state(ctappearance::local_clock);
    use_hook(|| {
        Timers::get().every(CLOCK_TICK, move || {
            let mut clock = clock;
            clock.set_if_modified(ctappearance::local_clock());
        })
    });
    clock
}

fn system_items() -> Vec<MenuItem> {
    let pending = |id: &str, title: &'static str| MenuItem::action(id, title).with_enabled(false);
    vec![
        pending("about", tr!("about")),
        MenuItem::Separator,
        pending("settings", tr!("settings")),
        MenuItem::Separator,
        pending("sleep", tr!("sleep")),
        pending("restart", tr!("restart")),
        pending("shut-down", tr!("shut-down")),
    ]
}

#[derive(PartialEq)]
enum Heading {
    System,
    Text(String, Font),
}

#[derive(PartialEq)]
struct Title {
    heading: Heading,
    items: Vec<MenuItem>,
    on_choose: Callback<String, ()>,
    ink: Rgba,
}

impl Component for Title {
    fn render(&self) -> impl IntoElement {
        let mut area = use_state(Area::default);
        let items = self.items.clone();
        let on_choose = self.on_choose.clone();
        let ink = self.ink;
        let (heading, alt): (Element, &str) = match &self.heading {
            Heading::System => (
                Image::system(SYSTEM_SYMBOL).font(BODY).color(ink).into(),
                tr!("system"),
            ),
            Heading::Text(label, face) => (text(label.clone(), *face, ink).into(), label),
        };
        rect()
            .a11y_role(AccessibilityRole::MenuItem)
            .a11y_alt(alt)
            .height(Size::fill())
            .padding(ITEM_PADDING)
            .center()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .on_press(move |_| {
                if items.is_empty() {
                    return;
                }
                let mut title_and_gap = *area.peek();
                title_and_gap.size.height += MENUBAR_MENU_GAP;
                pop_up(items.clone(), title_and_gap, on_choose.clone())
            })
            .child(heading)
    }
}
