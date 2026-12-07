use std::collections::HashMap;

use bk::extension::{DbusMenuLayout, LayoutItem, connection};
use bk::menu::{CheckState, MenuIcon, MenuItem, strip_mnemonic};
use bk::symbol::Symbol;
use ctdesign::Rgba;
use freya_core::prelude::*;
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::{Stream, StreamExt};
use zbus::proxy::CacheProperties;
use zbus::zvariant::OwnedValue;

use super::MenuAddress;

const DBUSMENU: &str = "com.canonical.dbusmenu";
const DESKTOP_OWNER: &str = "org.malaysia.Fushi";
const DESKTOP_OWNER_MENU: &str = "/MenuBar/app";

#[derive(Clone, PartialEq)]
pub struct AppMenu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

pub enum Request {
    Address(MenuAddress),
    Changed,
    Click(i32),
}

pub fn use_app_menus(
    address: State<MenuAddress>,
) -> (State<Vec<AppMenu>>, UnboundedSender<Request>) {
    let mut menus = use_state(Vec::new);
    let requests = use_hook(|| {
        let (requests, incoming) = unbounded();
        let (updates, mut updated) = unbounded();
        let worker = requests.clone();
        std::thread::spawn(move || async_io::block_on(run(worker, incoming, updates)));
        spawn(async move {
            while let Some(next) = updated.next().await {
                menus.set_if_modified(next);
            }
        });
        requests
    });
    use_side_effect({
        let requests = requests.clone();
        move || {
            let _ = requests.unbounded_send(Request::Address(address.read().clone()));
        }
    });
    (menus, requests)
}

async fn run(
    requests: UnboundedSender<Request>,
    mut incoming: UnboundedReceiver<Request>,
    updates: UnboundedSender<Vec<AppMenu>>,
) {
    let Ok(connection) = connection().await else {
        return;
    };
    let mut menu = None;
    let mut _signals = Vec::new();
    while let Some(request) = incoming.next().await {
        let about_to_show = match request {
            Request::Address(MenuAddress { service, path }) => {
                let (service, path) = if service.is_empty() {
                    (DESKTOP_OWNER.to_owned(), DESKTOP_OWNER_MENU.to_owned())
                } else {
                    (service, path)
                };
                (menu, _signals) = follow(&connection, service, path, &requests).await;
                true
            }
            Request::Changed => false,
            Request::Click(id) => {
                if let Some(menu) = &menu {
                    let clicked = (id, "clicked", OwnedValue::from(0i32), 0u32);
                    let _ = menu.call_method("Event", &clicked).await;
                }
                continue;
            }
        };
        let shown = match &menu {
            Some(menu) => menus(menu, about_to_show).await,
            None => Vec::new(),
        };
        if updates.unbounded_send(shown).is_err() {
            break;
        }
    }
}

async fn follow(
    connection: &zbus::Connection,
    service: String,
    path: String,
    requests: &UnboundedSender<Request>,
) -> (Option<zbus::Proxy<'static>>, Vec<zbus::Task<()>>) {
    let mut signals = Vec::new();
    if let Ok(bus) = zbus::fdo::DBusProxy::new(connection).await
        && let Ok(owners) = bus
            .receive_name_owner_changed_with_args(&[(0, service.as_str())])
            .await
    {
        signals.push(forward(connection, owners, requests));
    }
    let menu: Option<zbus::Proxy<'static>> = async {
        zbus::proxy::Builder::new(connection)
            .destination(service)?
            .path(path)?
            .interface(DBUSMENU)?
            .cache_properties(CacheProperties::No)
            .build()
            .await
    }
    .await
    .ok();
    if let Some(menu) = &menu
        && let Ok(changes) = menu.receive_all_signals().await
    {
        signals.push(forward(connection, changes, requests));
    }
    (menu, signals)
}

fn forward(
    connection: &zbus::Connection,
    mut stream: impl Stream + Unpin + Send + 'static,
    requests: &UnboundedSender<Request>,
) -> zbus::Task<()> {
    let requests = requests.clone();
    connection.executor().spawn(
        async move {
            while stream.next().await.is_some() {
                let _ = requests.unbounded_send(Request::Changed);
            }
        },
        "menubar-signals",
    )
}

async fn top_level(menu: &zbus::Proxy<'_>) -> Vec<LayoutItem> {
    let layout: zbus::Result<DbusMenuLayout> = menu
        .call("GetLayout", &(0i32, -1i32, Vec::<String>::new()))
        .await;
    layout
        .map(|(_, (_, _, children))| {
            children
                .into_iter()
                .filter_map(|child| child.try_into().ok())
                .collect()
        })
        .unwrap_or_default()
}

async fn menus(menu: &zbus::Proxy<'_>, about_to_show: bool) -> Vec<AppMenu> {
    let mut top = top_level(menu).await;
    if about_to_show {
        for (id, ..) in &top {
            let _ = menu.call::<_, _, bool>("AboutToShow", &(*id,)).await;
        }
        top = top_level(menu).await;
    }
    top.into_iter()
        .filter(|(_, properties, _)| visible(properties))
        .map(|(_, properties, children)| AppMenu {
            title: label(&properties),
            items: menu_items(children),
        })
        .collect()
}

fn property<T: TryFrom<OwnedValue>>(
    properties: &HashMap<String, OwnedValue>,
    name: &str,
) -> Option<T> {
    T::try_from(properties.get(name)?.try_clone().ok()?).ok()
}

fn visible(properties: &HashMap<String, OwnedValue>) -> bool {
    property::<bool>(properties, "visible") != Some(false) || alternate(properties)
}

fn alternate(properties: &HashMap<String, OwnedValue>) -> bool {
    property::<bool>(properties, "x-bk-alternate") == Some(true)
}

fn label(properties: &HashMap<String, OwnedValue>) -> String {
    strip_mnemonic(&property::<String>(properties, "label").unwrap_or_default())
}

fn menu_items(children: Vec<OwnedValue>) -> Vec<MenuItem> {
    children
        .into_iter()
        .filter_map(|child| {
            let (id, properties, children): LayoutItem = child.try_into().ok()?;
            visible(&properties).then(|| menu_item(id, &properties, children))
        })
        .collect()
}

fn swatch(hex: &str) -> Option<Rgba> {
    let [r, g, b, a] = u32::from_str_radix(hex.strip_prefix('#')?, 16)
        .ok()?
        .to_be_bytes();
    Some(Rgba::rgba8(r, g, b, a as f32 / 255.0))
}

fn icon(properties: &HashMap<String, OwnedValue>) -> Option<MenuIcon> {
    property::<String>(properties, "x-bk-symbol")
        .and_then(|name| Symbol::from_name(&name))
        .map(MenuIcon::System)
        .or_else(|| property::<String>(properties, "x-bk-svg").map(MenuIcon::svg))
        .or_else(|| {
            property::<String>(properties, "x-bk-color")
                .and_then(|hex| swatch(&hex))
                .map(MenuIcon::Swatch)
        })
        .or_else(|| {
            property::<Vec<u8>>(properties, "icon-data")
                .or_else(|| property::<Vec<u8>>(properties, "x-bk-image"))
                .map(|bytes| MenuIcon::Image(bytes.into()))
        })
}

fn menu_item(
    id: i32,
    properties: &HashMap<String, OwnedValue>,
    children: Vec<OwnedValue>,
) -> MenuItem {
    if property::<String>(properties, "type").as_deref() == Some("separator") {
        return MenuItem::Separator;
    }
    let enabled = property::<bool>(properties, "enabled").unwrap_or(true);
    let submenu = property::<String>(properties, "children-display").as_deref() == Some("submenu");
    let icon = icon(properties);
    match property::<String>(properties, "x-bk-kind").as_deref() {
        Some("palette") => return MenuItem::palette(menu_items(children)),
        Some("header") => {
            let mut header = MenuItem::header(label(properties)).with_icon(icon);
            if let Some(detail) = property::<String>(properties, "x-bk-detail") {
                header = header.with_detail(detail);
            }
            return header;
        }
        _ => {}
    }
    if submenu || !children.is_empty() {
        return MenuItem::submenu(label(properties), menu_items(children))
            .with_enabled(enabled)
            .with_icon(icon);
    }
    let state = property::<i32>(properties, "toggle-state");
    let check = match property::<String>(properties, "toggle-type").as_deref() {
        Some("checkmark") if state == Some(-1) => CheckState::Mixed,
        Some("checkmark") => CheckState::Checkbox(state == Some(1)),
        Some("radio") => CheckState::Radio(state == Some(1)),
        _ if property::<bool>(properties, "x-bk-minimized") == Some(true) => CheckState::Minimized,
        _ => CheckState::None,
    };
    let mut action = MenuItem::action(id.to_string(), label(properties))
        .with_enabled(enabled)
        .with_check(check)
        .with_icon(icon)
        .with_alternate(alternate(properties));
    if let Some(badge) = property::<String>(properties, "x-bk-badge") {
        action = action.with_badge(badge);
    }
    if let Some(keys) = property::<Vec<Vec<String>>>(properties, "shortcut")
        .and_then(|shortcuts| shortcuts.into_iter().next())
        .filter(|keys| !keys.is_empty())
    {
        action = action.with_shortcut(keys.join("+"));
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{StructureBuilder, Value};

    fn owned<T: Into<Value<'static>>>(value: T) -> OwnedValue {
        OwnedValue::try_from(value.into()).unwrap()
    }

    fn node(id: i32, properties: Vec<(&str, OwnedValue)>, children: Vec<OwnedValue>) -> OwnedValue {
        let properties: HashMap<String, OwnedValue> = properties
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        let structure = StructureBuilder::new()
            .add_field(id)
            .add_field(properties)
            .add_field(children)
            .build()
            .unwrap();
        owned(Value::Structure(structure))
    }

    #[test]
    fn the_bk_layout_maps_back_to_the_menu_items_that_made_it() {
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let layout = vec![
            node(
                1,
                vec![
                    ("label", owned("Share")),
                    ("enabled", owned(false)),
                    ("x-bk-kind", owned("header")),
                    ("x-bk-symbol", owned("Clock")),
                    ("x-bk-detail", owned("2 items")),
                ],
                vec![],
            ),
            node(
                2,
                vec![
                    ("label", owned("Home")),
                    ("x-bk-symbol", owned("Clock")),
                    ("x-bk-badge", owned("3")),
                    (
                        "shortcut",
                        owned(vec![vec![
                            "Control".to_owned(),
                            "Shift".to_owned(),
                            "H".to_owned(),
                        ]]),
                    ),
                ],
                vec![],
            ),
            node(
                3,
                vec![
                    ("label", owned("Home Alone")),
                    ("x-bk-alternate", owned(true)),
                    ("visible", owned(false)),
                ],
                vec![],
            ),
            node(
                4,
                vec![("label", owned("Custom")), ("x-bk-svg", owned("<svg/>"))],
                vec![],
            ),
            node(
                5,
                vec![("label", owned("Photo")), ("icon-data", owned(png.clone()))],
                vec![],
            ),
            node(
                6,
                vec![("label", owned("Window")), ("x-bk-minimized", owned(true))],
                vec![],
            ),
            node(
                7,
                vec![
                    ("label", owned("")),
                    ("children-display", owned("submenu")),
                    ("x-bk-kind", owned("palette")),
                ],
                vec![node(
                    8,
                    vec![("label", owned("Red")), ("x-bk-color", owned("#ff3b30ff"))],
                    vec![],
                )],
            ),
        ];
        let expected = vec![
            MenuItem::header("Share")
                .with_icon(MenuIcon::System(Symbol::Clock))
                .with_detail("2 items"),
            MenuItem::action("2", "Home")
                .with_icon(MenuIcon::System(Symbol::Clock))
                .with_badge("3")
                .with_shortcut("Control+Shift+H"),
            MenuItem::action("3", "Home Alone").with_alternate(true),
            MenuItem::action("4", "Custom").with_icon(MenuIcon::svg("<svg/>")),
            MenuItem::action("5", "Photo").with_icon(MenuIcon::Image(png.into())),
            MenuItem::action("6", "Window").with_check(CheckState::Minimized),
            MenuItem::palette(vec![
                MenuItem::action("8", "Red").with_icon(MenuIcon::Swatch(Rgba::rgb8(255, 59, 48))),
            ]),
        ];
        assert_eq!(menu_items(layout), expected);
    }
}
