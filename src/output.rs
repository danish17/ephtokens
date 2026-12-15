use comfy_table::modifiers::UTF8_ROUND_CORNERS;
use comfy_table::presets::{NOTHING, UTF8_FULL_CONDENSED};
use comfy_table::{Attribute, Cell, Color, ContentArrangement, Table};
use console::style;
use serde::Serialize;

pub fn is_tty() -> bool {
    console::user_attended()
}

pub fn print_json<T: Serialize>(value: &T) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
    );
}

pub fn new_table(headers: &[&str]) -> Table {
    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    if is_tty() {
        table
            .load_preset(UTF8_FULL_CONDENSED)
            .apply_modifier(UTF8_ROUND_CORNERS);
        let header_cells: Vec<Cell> = headers
            .iter()
            .map(|h| Cell::new(*h).add_attribute(Attribute::Bold).fg(Color::Cyan))
            .collect();
        table.set_header(header_cells);
    } else {
        table.load_preset(NOTHING);
        table.set_header(headers);
    }
    table
}

pub fn ok_label(text: &str) -> String {
    if is_tty() {
        style(text).green().bold().to_string()
    } else {
        text.to_string()
    }
}

pub fn warn_label(text: &str) -> String {
    if is_tty() {
        style(text).yellow().bold().to_string()
    } else {
        text.to_string()
    }
}

pub fn err_label(text: &str) -> String {
    if is_tty() {
        style(text).red().bold().to_string()
    } else {
        text.to_string()
    }
}

pub fn dim_label(text: &str) -> String {
    if is_tty() {
        style(text).dim().to_string()
    } else {
        text.to_string()
    }
}

pub fn cyan_label(text: &str) -> String {
    if is_tty() {
        style(text).cyan().to_string()
    } else {
        text.to_string()
    }
}

pub fn bold_label(text: &str) -> String {
    if is_tty() {
        style(text).bold().to_string()
    } else {
        text.to_string()
    }
}
