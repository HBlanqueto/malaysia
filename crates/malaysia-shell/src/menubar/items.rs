use std::collections::HashMap;

use bk::extension::LayoutItem;
use bk::menu::{CheckState, MenuIcon, MenuItem};
use bk::symbol::Symbol;
use ctdesign::Rgba;
use zbus::zvariant::OwnedValue;

type Properties = HashMap<String, OwnedValue>;

#[derive(Clone, PartialEq)]
pub struct AppMenu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

pub fn app_menu((_, properties, children): LayoutItem) -> Option<AppMenu> {
    visible(&properties).then(|| AppMenu {
        title: label(&properties),
        items: menu_items(children),
    })
}

fn property<T: TryFrom<OwnedValue>>(properties: &Properties, name: &str) -> Option<T> {
    T::try_from(properties.get(name)?.try_clone().ok()?).ok()
}

fn text(properties: &Properties, name: &str) -> Option<String> {
    property(properties, name)
}

fn flag(properties: &Properties, name: &str, default: bool) -> bool {
    property(properties, name).unwrap_or(default)
}

fn alternate(properties: &Properties) -> bool {
    flag(properties, "x-bk-alternate", false)
}

fn visible(properties: &Properties) -> bool {
    flag(properties, "visible", true) || alternate(properties)
}

fn label(properties: &Properties) -> String {
    without_mnemonic(&text(properties, "label").unwrap_or_default())
}

fn without_mnemonic(label: &str) -> String {
    let mut shown = String::new();
    let mut chars = label.chars();
    while let Some(next) = chars.next() {
        if next == '_' {
            shown.extend(chars.next());
        } else {
            shown.push(next);
        }
    }
    shown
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

fn icon(properties: &Properties) -> Option<MenuIcon> {
    let named = |name| text(properties, name);
    let image = |name| property::<Vec<u8>>(properties, name);
    named("x-bk-symbol")
        .and_then(|name| Symbol::from_name(&name))
        .map(MenuIcon::System)
        .or_else(|| named("x-bk-svg").map(MenuIcon::svg))
        .or_else(|| {
            named("x-bk-color")
                .and_then(|hex| swatch(&hex))
                .map(MenuIcon::Swatch)
        })
        .or_else(|| {
            image("icon-data")
                .or_else(|| image("x-bk-image"))
                .map(|bytes| MenuIcon::Image(bytes.into()))
        })
}

fn check(properties: &Properties) -> CheckState {
    let state = property::<i32>(properties, "toggle-state");
    match text(properties, "toggle-type").as_deref() {
        Some("checkmark") if state == Some(-1) => CheckState::Mixed,
        Some("checkmark") => CheckState::Checkbox(state == Some(1)),
        Some("radio") => CheckState::Radio(state == Some(1)),
        _ if flag(properties, "x-bk-minimized", false) => CheckState::Minimized,
        _ => CheckState::None,
    }
}

fn shortcut(properties: &Properties) -> Option<String> {
    let shortcuts: Vec<Vec<String>> = property(properties, "shortcut")?;
    let keys = shortcuts.first().filter(|keys| !keys.is_empty())?;
    Some(keys.join("+"))
}

fn menu_item(id: i32, properties: &Properties, children: Vec<OwnedValue>) -> MenuItem {
    if text(properties, "type").as_deref() == Some("separator") {
        return MenuItem::Separator;
    }
    let icon = icon(properties);
    match text(properties, "x-bk-kind").as_deref() {
        Some("palette") => return MenuItem::palette(menu_items(children)),
        Some("header") => {
            let header = MenuItem::header(label(properties)).with_icon(icon);
            return match text(properties, "x-bk-detail") {
                Some(detail) => header.with_detail(detail),
                None => header,
            };
        }
        _ => {}
    }
    let enabled = flag(properties, "enabled", true);
    let submenu = text(properties, "children-display").as_deref() == Some("submenu");
    if submenu || !children.is_empty() {
        return MenuItem::submenu(label(properties), menu_items(children))
            .with_enabled(enabled)
            .with_icon(icon);
    }
    let mut action = MenuItem::action(id.to_string(), label(properties))
        .with_enabled(enabled)
        .with_check(check(properties))
        .with_icon(icon)
        .with_alternate(alternate(properties));
    if let Some(badge) = text(properties, "x-bk-badge") {
        action = action.with_badge(badge);
    }
    if let Some(keys) = shortcut(properties) {
        action = action.with_shortcut(keys);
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
    fn an_underscore_marks_a_letter_and_two_are_one_underscore() {
        assert_eq!(without_mnemonic("_File"), "File");
        assert_eq!(without_mnemonic("Save _As"), "Save As");
        assert_eq!(without_mnemonic("my__notes.txt"), "my_notes.txt");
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
