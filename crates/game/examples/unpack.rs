//! Writes a stored save out plain, to read or to edit; one that is plain comes
//! out as it is, and the game opens either:
//!
//! ```text
//! cargo run -p tarrowby-idle --example unpack -- save_auto.ron > plain.ron
//! ```

use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args_os().nth(1).ok_or("which file?")?;
    let stored = std::fs::read_to_string(file)?;
    let text = game::session::pack::unpack(&stored).map_err(|e| format!("{e:?}"))?;
    std::io::stdout().write_all(text.as_bytes())?;
    Ok(())
}
