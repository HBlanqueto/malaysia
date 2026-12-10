mod apps;
mod dock;
mod layer;
mod localize {
    bk::localize!();
}
mod menubar;
mod toplevels;

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("menubar") => Ok(menubar::run()?),
        Some("dock") => Ok(dock::run()?),
        _ => Err("usage: malaysia-shell menubar|dock".into()),
    }
}
