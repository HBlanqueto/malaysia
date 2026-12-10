use std::pin::pin;
use std::time::Duration;

use bk::extension::{DbusMenuLayout, LayoutItem, connection, export};
use freya_core::prelude::*;
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::future::{Either, select};
use futures_util::{FutureExt, Stream, StreamExt};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use super::MenuAddress;
use super::items::{AppMenu, app_menu};
use crate::apps::FUSHI;

const DBUSMENU: &str = "com.canonical.dbusmenu";
const REGISTRAR: &str = "com.canonical.AppMenu.Registrar";
const REGISTRAR_PATH: &str = "/com/canonical/AppMenu/Registrar";
const RESTART_DELAY: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_millis(500);

#[derive(Clone, Default, PartialEq)]
pub struct Shown {
    pub address: MenuAddress,
    pub menus: Vec<AppMenu>,
}

pub enum Request {
    Follow(MenuAddress),
    Click(MenuAddress, i32),
}

pub fn use_app_menus(address: State<MenuAddress>) -> (State<Shown>, UnboundedSender<Request>) {
    let mut shown = use_state(Shown::default);
    let requests = use_hook(|| {
        let (requests, incoming) = unbounded();
        let (updates, mut updated) = unbounded();
        std::thread::spawn(move || async_io::block_on(run(incoming, updates)));
        spawn(async move {
            while let Some(next) = updated.next().await {
                shown.set_if_modified(next);
            }
        });
        requests
    });
    use_side_effect({
        let requests = requests.clone();
        move || {
            let _ = requests.unbounded_send(Request::Follow(address.read().or_fushi()));
        }
    });
    (shown, requests)
}

async fn run(mut incoming: UnboundedReceiver<Request>, updates: UnboundedSender<Shown>) {
    let Ok(connection) = connection().await else {
        return;
    };
    serve_registrar(&connection).await;
    let _fushi = connection
        .executor()
        .spawn(keep_fushi_running(connection.clone()), "menubar-fushi");
    let mut following = None;
    while let Some(request) = incoming.next().await {
        match request {
            Request::Follow(address) => {
                drop(following.take());
                following = Some(connection.executor().spawn(
                    follow(connection.clone(), address, updates.clone()),
                    "menubar-follow",
                ));
            }
            Request::Click(address, id) => {
                let connection = connection.clone();
                connection
                    .clone()
                    .executor()
                    .spawn(
                        async move { click(&connection, &address, id).await },
                        "menubar-click",
                    )
                    .detach();
            }
        }
    }
}

struct Registrar;

#[zbus::interface(name = "com.canonical.AppMenu.Registrar")]
impl Registrar {
    fn register_window(&self, _window: u32, _menu: OwnedObjectPath) {}

    fn unregister_window(&self, _window: u32) {}
}

async fn serve_registrar(connection: &zbus::Connection) {
    if export(connection, REGISTRAR_PATH, Registrar).await
        && let Err(error) = connection.request_name(REGISTRAR).await
    {
        eprintln!("{REGISTRAR} is not served: {error}");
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

async fn click(connection: &zbus::Connection, address: &MenuAddress, id: i32) {
    let clicked = connection
        .call_method(
            Some(address.service.as_str()),
            address.path.as_str(),
            Some(DBUSMENU),
            "Event",
            &(id, "clicked", OwnedValue::from(0i32), 0u32),
        )
        .await;
    if let Err(error) = clicked {
        eprintln!("the menu item was not chosen: {error}");
    }
}

async fn follow(
    connection: zbus::Connection,
    address: MenuAddress,
    updates: UnboundedSender<Shown>,
) -> zbus::Result<()> {
    let show = |menus| {
        let address = address.clone();
        let _ = updates.unbounded_send(Shown { address, menus });
    };
    let menu: zbus::Result<zbus::Proxy<'static>> = async {
        zbus::proxy::Builder::new(&connection)
            .destination(address.service.clone())?
            .path(address.path.clone())?
            .interface(DBUSMENU)?
            .cache_properties(CacheProperties::No)
            .build()
            .await
    }
    .await;
    let menu = menu.inspect_err(|_| show(Vec::new()))?;
    let (changed, mut changes) = unbounded();
    let owners = zbus::fdo::DBusProxy::new(&connection)
        .await?
        .receive_name_owner_changed_with_args(&[(0, address.service.as_str())])
        .await?;
    let _owners = forward(&connection, owners, &changed);
    let first = async {
        let signals = menu.receive_all_signals().await?;
        let signals = forward(&connection, signals, &changed);
        zbus::Result::Ok((menus(&menu, true).await, signals))
    };
    let (first, _signals) = match select(pin!(first), async_io::Timer::after(PATIENCE)).await {
        Either::Left((first, _)) => first?,
        Either::Right((_, first)) => {
            show(Vec::new());
            first.await?
        }
    };
    show(first);
    while changes.next().await.is_some() {
        while let Some(Some(())) = changes.next().now_or_never() {}
        show(menus(&menu, false).await);
    }
    Ok(())
}

fn forward(
    connection: &zbus::Connection,
    mut stream: impl Stream + Unpin + Send + 'static,
    changed: &UnboundedSender<()>,
) -> zbus::Task<()> {
    let changed = changed.clone();
    connection.executor().spawn(
        async move {
            while stream.next().await.is_some() {
                let _ = changed.unbounded_send(());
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
