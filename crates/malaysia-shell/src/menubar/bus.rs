use std::time::Duration;

use bk::extension::{DbusMenuLayout, LayoutItem, connection};
use freya_core::prelude::*;
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::{Stream, StreamExt};
use zbus::proxy::CacheProperties;
use zbus::zvariant::OwnedValue;

use super::MenuAddress;
use super::items::{AppMenu, app_menu};
use crate::apps::FUSHI;

const DBUSMENU: &str = "com.canonical.dbusmenu";
const FUSHI_MENU: &str = "/MenuBar/app";
const RESTART_DELAY: Duration = Duration::from_secs(1);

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
    let _fushi = connection
        .executor()
        .spawn(keep_fushi_running(connection.clone()), "menubar-fushi");
    let mut menu = None;
    let mut _signals = Vec::new();
    while let Some(request) = incoming.next().await {
        let about_to_show = match request {
            Request::Address(MenuAddress { service, path }) => {
                let (service, path) = if service.is_empty() {
                    (FUSHI.to_owned(), FUSHI_MENU.to_owned())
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

async fn keep_fushi_running(connection: zbus::Connection) -> zbus::Result<()> {
    let bus = zbus::fdo::DBusProxy::new(&connection).await?;
    let mut owners = bus
        .receive_name_owner_changed_with_args(&[(0, FUSHI)])
        .await?;
    loop {
        if let Err(error) = bus.start_service_by_name(FUSHI.try_into()?, 0).await {
            eprintln!("Fushi did not start: {error}");
        }
        loop {
            let Some(change) = owners.next().await else {
                return Ok(());
            };
            if change.args()?.new_owner().is_none() {
                break;
            }
        }
        async_io::Timer::after(RESTART_DELAY).await;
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
    top.into_iter().filter_map(app_menu).collect()
}
