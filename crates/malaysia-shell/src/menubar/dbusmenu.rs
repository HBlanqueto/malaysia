use std::collections::HashMap;

use bk::extension::{DbusMenuLayout, LayoutItem, connection};
use bk::menu::{CheckState, MenuItem, strip_mnemonic};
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
    property::<bool>(properties, "visible") != Some(false)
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
    if submenu || !children.is_empty() {
        return MenuItem::submenu(label(properties), menu_items(children)).with_enabled(enabled);
    }
    let state = property::<i32>(properties, "toggle-state");
    let check = match property::<String>(properties, "toggle-type").as_deref() {
        Some("checkmark") if state == Some(-1) => CheckState::Mixed,
        Some("checkmark") => CheckState::Checkbox(state == Some(1)),
        Some("radio") => CheckState::Radio(state == Some(1)),
        _ => CheckState::None,
    };
    MenuItem::action(id.to_string(), label(properties))
        .with_enabled(enabled)
        .with_check(check)
}
