mod localize {
    bk::localize!();
}
mod menubar;

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("menubar") => Ok(menubar::run()?),
        _ => Err("usage: malaysia-shell menubar".into()),
    }
}
