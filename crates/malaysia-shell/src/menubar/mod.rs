mod dbusmenu;
mod focus;
mod layer;

use std::time::Duration;

use bk::menu::{MenuItem, pop_up};
use bk::platform::{RunError, Timers};
use bk::style::text;
use bk::symbol::{Image, Symbol};
use bk::theme::{color, resolved};
use ctdesign::{BODY, Font, HEADLINE, MENUBAR_HEIGHT, MENUBAR_ITEM_PADDING_X, MENUBAR_MENU_GAP};
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Size};

use crate::localize::tr;
use dbusmenu::{Request, use_app_menus};

const SYSTEM_SYMBOL: Symbol = Symbol::DesktopComputer;
const CLOCK_TICK: Duration = Duration::from_secs(1);

#[derive(Clone, Default, PartialEq)]
pub struct MenuAddress {
    pub service: String,
    pub path: String,
}

pub fn run() -> Result<(), RunError> {
    let address = State::create_global(MenuAddress::default());
    layer::run_bar(AppComponent::new(Bar(address)), address)
}

struct Bar(State<MenuAddress>);

impl App for Bar {
    fn render(&self) -> impl IntoElement {
        let (menus, requests) = use_app_menus(self.0);
        let clock = use_clock();
        let shell = resolved().shell;
        let choose = Callback::new(move |id: String| {
            if let Ok(id) = id.parse() {
                let _ = requests.unbounded_send(Request::Click(id));
            }
        });
        let titles = menus
            .read()
            .iter()
            .enumerate()
            .map(|(index, menu)| {
                let face = if index == 0 { HEADLINE } else { BODY };
                Title {
                    heading: Heading::Text(menu.title.clone(), face),
                    items: menu.items.clone(),
                    on_choose: choose.clone(),
                }
                .into()
            })
            .collect::<Vec<Element>>();
        let time = (*clock.read())
            .map(|(hour, minute)| format!("{hour:02}:{minute:02}"))
            .unwrap_or_default();
        rect()
            .a11y_role(AccessibilityRole::MenuBar)
            .width(Size::fill())
            .height(Size::px(MENUBAR_HEIGHT as f32))
            .background(color(shell.bar))
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .child(Title {
                heading: Heading::System,
                items: system_items(),
                on_choose: Callback::new(|_: String| {}),
            })
            .children(titles)
            .child(rect().width(Size::flex(1.0)))
            .child(
                rect()
                    .padding(Gaps::new(
                        0.0,
                        MENUBAR_ITEM_PADDING_X,
                        0.0,
                        MENUBAR_ITEM_PADDING_X,
                    ))
                    .child(text(time, BODY, shell.text)),
            )
    }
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
    vec![
        MenuItem::action("about", tr!("about")),
        MenuItem::Separator,
        MenuItem::action("settings", tr!("settings")),
        MenuItem::Separator,
        MenuItem::action("sleep", tr!("sleep")).with_enabled(false),
        MenuItem::action("restart", tr!("restart")).with_enabled(false),
        MenuItem::action("shut-down", tr!("shut-down")).with_enabled(false),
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
}

impl Component for Title {
    fn render(&self) -> impl IntoElement {
        let mut area = use_state(Area::default);
        let items = self.items.clone();
        let on_choose = self.on_choose.clone();
        let ink = resolved().shell.text;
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
            .padding(Gaps::new(
                0.0,
                MENUBAR_ITEM_PADDING_X,
                0.0,
                MENUBAR_ITEM_PADDING_X,
            ))
            .center()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .on_press(move |_| {
                let mut title_and_gap = *area.peek();
                title_and_gap.size.height += MENUBAR_MENU_GAP;
                pop_up(items.clone(), title_and_gap, on_choose.clone())
            })
            .child(heading)
    }
}
