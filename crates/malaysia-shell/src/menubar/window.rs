use std::fmt::Write;

use bk::extension::Runtime;
use bk::menu::{MenuIcon, MenuItem};
use limitless::client::arrange::limitless_arrange_v1::limitless_arrange_v1::{
    Event, Layout, LimitlessArrangeV1,
};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::items::AppMenu;
use crate::layer::Shell;
use crate::localize::tr;

const ARRANGE: &str = "arrange-";

pub fn arrangement(id: &str) -> Option<Layout> {
    Layout::try_from(id.strip_prefix(ARRANGE)?.parse::<u32>().ok()?).ok()
}

pub fn with_window_menu(mut menus: Vec<AppMenu>) -> Vec<AppMenu> {
    let is = |menu: &AppMenu, titles: [&str; 2]| titles.contains(&menu.title.as_str());
    if let Some(menu) = menus
        .iter_mut()
        .find(|menu| is(menu, [tr!("window"), "Window"]))
    {
        let size_group_end = menu
            .items
            .iter()
            .position(|item| *item == MenuItem::Separator)
            .unwrap_or(menu.items.len());
        menu.items
            .splice(size_group_end..size_group_end, system_items());
    } else {
        let help = menus
            .iter()
            .position(|menu| is(menu, [tr!("help"), "Help"]));
        let mut items = vec![
            MenuItem::action("minimize", tr!("minimize"))
                .with_shortcut("Super+M")
                .with_enabled(false),
            arrange(Layout::Zoom, tr!("zoom"), None, None),
        ];
        items.extend(system_items());
        let menu = AppMenu {
            title: tr!("window").into(),
            items,
        };
        menus.insert(help.unwrap_or(menus.len()), menu);
    }
    menus
}

fn system_items() -> [MenuItem; 5] {
    let divided = [[0.0, 0.0, 0.47, 1.0, 0.45], [0.53, 0.0, 0.47, 1.0, 0.45]];
    [
        arrange(Layout::Fill, tr!("fill"), Some("Control+Super+F"), None),
        arrange(Layout::Center, tr!("center"), Some("Control+Super+C"), None),
        MenuItem::Separator,
        MenuItem::submenu(tr!("move-and-resize"), move_and_resize())
            .with_icon(icon(&[[0.0, 0.0, 0.5, 1.0, 1.0]])),
        MenuItem::submenu(
            tr!("full-screen-tile"),
            vec![
                arrange(
                    Layout::FullScreenLeft,
                    tr!("tile-left-of-screen"),
                    Some("Control+Alt+Left"),
                    None,
                ),
                arrange(
                    Layout::FullScreenRight,
                    tr!("tile-right-of-screen"),
                    Some("Control+Alt+Right"),
                    None,
                ),
            ],
        )
        .with_icon(icon(&divided)),
    ]
}

fn move_and_resize() -> Vec<MenuItem> {
    let cell = |x: f32, y: f32, w: f32, h: f32| [x, y, w, h, 1.0];
    let pair = |front: [f32; 5], [x, y, w, h, _]: [f32; 5]| icon(&[front, [x, y, w, h, 0.45]]);
    let (left, right) = (cell(0.0, 0.0, 0.5, 1.0), cell(0.5, 0.0, 0.5, 1.0));
    let (top, bottom) = (cell(0.0, 0.0, 1.0, 0.5), cell(0.0, 0.5, 1.0, 0.5));
    let quarter = |x, y| cell(x, y, 0.5, 0.5);
    let with =
        |layout, label, keys, shape: [f32; 5]| arrange(layout, label, keys, Some(icon(&[shape])));
    vec![
        MenuItem::header(tr!("halves")),
        with(Layout::Left, tr!("left"), Some("Control+Super+Left"), left),
        with(
            Layout::Right,
            tr!("right"),
            Some("Control+Super+Right"),
            right,
        ),
        with(Layout::Top, tr!("top"), Some("Control+Super+Up"), top),
        with(
            Layout::Bottom,
            tr!("bottom"),
            Some("Control+Super+Down"),
            bottom,
        ),
        MenuItem::Separator,
        MenuItem::header(tr!("quarters")),
        with(Layout::TopLeft, tr!("top-left"), None, quarter(0.0, 0.0)),
        with(Layout::TopRight, tr!("top-right"), None, quarter(0.5, 0.0)),
        with(
            Layout::BottomLeft,
            tr!("bottom-left"),
            None,
            quarter(0.0, 0.5),
        ),
        with(
            Layout::BottomRight,
            tr!("bottom-right"),
            None,
            quarter(0.5, 0.5),
        ),
        MenuItem::Separator,
        MenuItem::header(tr!("arrange")),
        arrange(
            Layout::LeftRight,
            tr!("left-and-right"),
            Some("Control+Shift+Super+Left"),
            Some(pair(left, right)),
        ),
        arrange(
            Layout::RightLeft,
            tr!("right-and-left"),
            Some("Control+Shift+Super+Right"),
            Some(pair(right, left)),
        ),
        arrange(
            Layout::TopBottom,
            tr!("top-and-bottom"),
            Some("Control+Shift+Super+Up"),
            Some(pair(top, bottom)),
        ),
        arrange(
            Layout::BottomTop,
            tr!("bottom-and-top"),
            Some("Control+Shift+Super+Down"),
            Some(pair(bottom, top)),
        ),
        arrange(
            Layout::Quarters,
            tr!("in-quarters"),
            None,
            Some(icon(&[
                quarter(0.0, 0.0),
                [0.5, 0.0, 0.5, 0.5, 0.45],
                [0.0, 0.5, 0.5, 0.5, 0.45],
                quarter(0.5, 0.5),
            ])),
        ),
        MenuItem::Separator,
        arrange(
            Layout::Restore,
            tr!("return-to-previous-size"),
            Some("Control+Super+R"),
            None,
        ),
    ]
}

fn arrange(
    layout: Layout,
    label: &'static str,
    keys: Option<&'static str>,
    icon: Option<MenuIcon>,
) -> MenuItem {
    let item = MenuItem::action(format!("{ARRANGE}{}", layout as u32), label).with_icon(icon);
    match keys {
        Some(keys) => item.with_shortcut(keys),
        None => item,
    }
}

fn icon(cells: &[[f32; 5]]) -> MenuIcon {
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">"#,
    );
    for [x, y, w, h, opacity] in cells {
        let _ = write!(
            svg,
            r#"<rect x="{}" y="{}" width="{}" height="{}" fill="currentColor" fill-opacity="{opacity}"/>"#,
            2.0 + 12.0 * x,
            3.0 + 10.0 * y,
            12.0 * w,
            10.0 * h,
        );
    }
    svg.push_str(r#"<rect x="1.25" y="2.25" width="13.5" height="11.5" rx="2.2" fill="none" stroke="currentColor" stroke-width="1.3"/></svg>"#);
    MenuIcon::svg(svg)
}

impl Dispatch<LimitlessArrangeV1, Shell> for Runtime {
    fn event(
        _: &mut Self,
        _: &LimitlessArrangeV1,
        _: Event,
        _: &Shell,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(title: &str, items: Vec<MenuItem>) -> AppMenu {
        AppMenu {
            title: title.into(),
            items,
        }
    }

    #[test]
    fn the_arrangements_join_an_apps_window_menu_after_its_size_group_or_a_new_one_before_help() {
        let size_group = vec![
            MenuItem::action("1", "Minimize"),
            MenuItem::Separator,
            MenuItem::action("2", "Bring All to Front"),
        ];
        let joined = with_window_menu(vec![menu("Fushi", Vec::new()), menu("Window", size_group)]);
        let fill = format!("{ARRANGE}{}", Layout::Fill as u32);
        assert!(matches!(&joined[1].items[1], MenuItem::Action { id, .. } if *id == fill));
        assert_eq!(joined[1].items.len(), 3 + system_items().len());
        assert_eq!(joined[1].items[6], MenuItem::Separator);

        let added = with_window_menu(vec![
            menu("KCalc", Vec::new()),
            menu(tr!("help"), Vec::new()),
        ]);
        let titles: Vec<_> = added.iter().map(|menu| menu.title.as_str()).collect();
        assert_eq!(titles, ["KCalc", tr!("window"), tr!("help")]);
        assert_eq!(
            arrangement(&format!("{ARRANGE}{}", Layout::Quarters as u32)),
            Some(Layout::Quarters)
        );
        assert_eq!(arrangement("12"), None);
    }
}
