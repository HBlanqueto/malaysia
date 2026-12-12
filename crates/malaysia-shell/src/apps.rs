use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use bk::extension::connection;
use ctappearance::{file_uri, language, xdg};
use freya_core::prelude::Bytes;
use zbus::zvariant::Value;

pub const FUSHI: &str = "org.malaysia.Fushi";
const APPLICATION: &str = "org.freedesktop.Application";
const ICON_SIZES: [&str; 6] = [
    "scalable", "512x512", "256x256", "128x128", "64x64", "48x48",
];

#[derive(Clone)]
pub struct App {
    pub name: String,
    id: String,
    icon: Option<String>,
    exec: String,
    dbus_activatable: bool,
}

impl App {
    pub fn find(id: &str) -> Option<App> {
        let file = format!("applications/{id}.desktop");
        let entry = data_dirs().find_map(|dir| std::fs::read_to_string(dir.join(&file)).ok())?;
        let name = language::requested_languages(None, language::locale_languages)
            .iter()
            .flat_map(|tag| [tag.replace('-', "_"), tag.chars().take(2).collect()])
            .find_map(|locale| value(&entry, &format!("Name[{locale}]")))
            .or_else(|| value(&entry, "Name"))?;
        Some(App {
            name: name.to_owned(),
            id: id.to_owned(),
            icon: value(&entry, "Icon").map(str::to_owned),
            exec: value(&entry, "Exec")?.replace(r"\\", r"\"),
            dbus_activatable: value(&entry, "DBusActivatable") == Some("true"),
        })
    }

    pub fn icon(&self) -> Option<Bytes> {
        themed_icon(self.icon.as_deref()?)
    }

    pub fn icon_document(&self) -> Option<PathBuf> {
        let name = self.icon.as_deref()?;
        data_dirs()
            .map(|dir| dir.join(format!("icons/hicolor/scalable/apps/{name}.icon")))
            .find(|path| path.join("icon.json").is_file())
    }

    pub fn open(&self, files: &[PathBuf]) {
        let (app, files) = (self.clone(), files.to_vec());
        std::thread::spawn(move || {
            let bus = app
                .dbus_activatable
                .then(|| async_io::block_on(connection()).ok())
                .flatten();
            match bus {
                Some(bus) => {
                    if let Err(error) = async_io::block_on(app.activate(&bus, &files)) {
                        eprintln!("{} did not open: {error}", app.name);
                    }
                }
                None => app.execute(&files),
            }
        });
    }

    async fn activate(&self, bus: &zbus::Connection, files: &[PathBuf]) -> zbus::Result<()> {
        let (name, path) = (Some(self.id.as_str()), object_path(&self.id));
        let platform_data = HashMap::<&str, Value>::new();
        if files.is_empty() {
            bus.call_method(
                name,
                path.as_str(),
                Some(APPLICATION),
                "Activate",
                &(platform_data,),
            )
            .await
            .map(drop)
        } else {
            let uris: Vec<String> = files.iter().map(|file| file_uri(file)).collect();
            bus.call_method(
                name,
                path.as_str(),
                Some(APPLICATION),
                "Open",
                &(uris, platform_data),
            )
            .await
            .map(drop)
        }
    }

    fn execute(&self, files: &[PathBuf]) {
        let exited = Command::new("sh")
            .args(["-c", &command_line(&self.exec), "sh"])
            .args(files)
            .status();
        match exited {
            Ok(status) if !status.success() => {
                eprintln!("{} ({}) ended with {status}", self.name, self.exec)
            }
            Ok(_) => {}
            Err(error) => eprintln!("{} did not open: {error}", self.name),
        }
    }
}

fn object_path(id: &str) -> String {
    format!("/{}", id.replace('.', "/").replace('-', "_"))
}

fn data_dirs() -> impl Iterator<Item = PathBuf> {
    xdg::data_home().into_iter().chain(xdg::data_dirs())
}

fn value<'a>(entry: &'a str, key: &str) -> Option<&'a str> {
    entry
        .lines()
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(name, _)| name.trim_end() == key)
        .map(|(_, value)| value.trim())
}

fn themed_icon(name: &str) -> Option<Bytes> {
    let read = |path: &Path| std::fs::read(path).ok().map(Bytes::from);
    if name.starts_with('/') {
        return read(Path::new(name));
    }
    data_dirs().find_map(|dir| {
        ICON_SIZES
            .iter()
            .map(|size| format!("icons/hicolor/{size}/apps"))
            .chain(["pixmaps".to_owned()])
            .flat_map(|folder| ["svg", "png"].map(|kind| format!("{folder}/{name}.{kind}")))
            .find_map(|file| read(&dir.join(file)))
    })
}

fn command_line(exec: &str) -> String {
    let mut line = String::new();
    let mut chars = exec.chars();
    while let Some(next) = chars.next() {
        if next != '%' {
            line.push(next);
            continue;
        }
        match chars.next() {
            Some('%') => line.push('%'),
            Some('f' | 'F' | 'u' | 'U') => line.push_str("\"$@\""),
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exec_line_takes_the_files_drops_the_other_codes_and_keeps_a_literal_percent() {
        assert_eq!(command_line("app %i --at 50%% %U"), r#"app  --at 50% "$@""#);
    }

    #[test]
    fn a_value_is_read_from_the_main_group_and_never_from_an_action() {
        let entry = "[Desktop Entry]\nName = Files\n[Desktop Action new]\nExec=files --new\n";
        assert_eq!(value(entry, "Name"), Some("Files"));
        assert_eq!(value(entry, "Exec"), None);
    }
}
