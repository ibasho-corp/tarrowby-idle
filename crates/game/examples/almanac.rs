//! Prints pages of the Almanac as their views give them:
//! `cargo run -p tarrowby-idle --example almanac -- hatchet log_birch creature:2`.

#![allow(clippy::print_stdout, clippy::panic, reason = "it prints")]

use game::fmt::Fmt;
use game::pages::almanac::{Almanac, Entry, Page, RecipeView, Row, Section};
use game::text::Text;
use rules::Sim;

fn row(row: &Row) {
    let all = [&row.amount, &row.name, &row.note, &row.locked];
    let words: Vec<&str> = all.into_iter().map(|w| &**w).collect();
    println!("    {}", words.join(" | "));
}

fn section(section: &Section) {
    println!("  {}", section.title);
    section.rows.iter().for_each(row);
    if !section.undiscovered.is_empty() {
        println!("    {}", section.undiscovered);
    }
}

fn recipe(recipe: &RecipeView) {
    println!("  [{}] {}", recipe.name, recipe.locked);
    recipe.needs.iter().for_each(row);
    for fact in &recipe.facts {
        println!("    {}: {}", fact.label, fact.value);
    }
    section(&recipe.materials);
    recipe.gives.iter().for_each(section);
}

fn print(page: &Page) {
    println!("== {} ({})\n  {}", page.name, page.sort, page.about);
    if !page.recipes.is_empty() {
        println!("  {}", page.recipes_title);
    }
    page.recipes.iter().for_each(recipe);
    if let Some(sells) = &page.sells {
        println!("  {} {}", sells.title, sells.none);
        println!("    {}", sells.heads.join(" | "));
        for r in &sells.rows {
            let yours = if r.yours { &*sells.yours } else { "" };
            println!(
                "    {} | {} | ({}) {yours}",
                r.quality, r.method, r.pays.words
            );
        }
        if let Some((label, size)) = &sells.bundle {
            println!("  {label}: {size}");
        }
    }
    if let Some(have) = &page.have {
        println!("  {}: {}", have.label, have.value);
    }
    for fact in &page.facts {
        println!("  {}: {}{:?}", fact.label, fact.value, fact.copper);
    }
    page.left.iter().for_each(section);
    println!("  ----");
    page.sections.iter().for_each(section);
}

fn main() {
    let ctx = game::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
    let content = &ctx.game.own;
    let sim = Sim::new(content.clone(), 1);
    let (text, fmt) = (Text::over(&ctx, &content.text), Fmt::of(&ctx));
    let almanac = Almanac::of(content);
    for id in std::env::args().skip(1) {
        let item = content.items.find(&id).map(|(item, _)| Entry::Item(item));
        let named = |entry: &Entry| {
            let (kind, n) = entry.parts();
            format!("{kind}:{n}") == id
        };
        let item = item.or_else(|| almanac.entries().find(named));
        let page = item.and_then(|entry| almanac.page(&sim, entry, &text, &fmt));
        match page {
            Some(page) => print(&page),
            None => println!("no page: {id}"),
        }
    }
}
