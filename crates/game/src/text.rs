//! The game's text by key (architecture §13.1): a UI key's from
//! `files/en.ron` through the engine's language, else a content key's from
//! the built content (`skill.woodcutting`, `item.log_birch`), whose text
//! the content files hold. Either may write `{game}` for the game's
//! title, which only `shuyi.ron` holds ([`APP`]).

use std::collections::BTreeMap;

use shuyi::prelude::*;

use crate::Data;
use crate::app_info::APP;

/// Where `{game}` goes in a text.
// check-text: not player text, a placeholder
pub const GAME: &str = "{game}";

/// The game's text: its UI keys and its content's.
#[derive(Clone, Copy)]
pub struct Text<'a> {
    ctx: &'a Ctx<Data>,
    /// The content's text: the game's own, or a world's on other content.
    content: &'a BTreeMap<String, String>,
}

impl std::fmt::Debug for Text<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // check-text: not player text, a debug name
        f.write_str("Text")
    }
}

impl<'a> Text<'a> {
    /// The text of the game `ctx` runs.
    pub fn of(ctx: &'a Ctx<Data>) -> Self {
        Self::over(ctx, &ctx.game.own.text)
    }

    /// The UI text of the game `ctx` runs over the content text `content`
    /// (a world's, which may be on other content than the game's).
    pub fn over(ctx: &'a Ctx<Data>, content: &'a BTreeMap<String, String>) -> Self {
        Text { ctx, content }
    }

    /// The game `ctx` it reads its UI text from.
    pub fn ctx(&self) -> &'a Ctx<Data> {
        self.ctx
    }

    /// `key`'s text, `{game}` filled: a UI key's, else a content key's,
    /// else the key itself (a missing content key shows, never panics).
    pub fn get(&self, key: &str) -> String {
        let ui = self.ctx.game.lang().has(key).then(|| self.ctx.text(key));
        pick(ui, self.content, key)
    }
}

impl Text<'_> {
    /// The text for `key`, if the UI or the content has one.
    pub fn find(&self, key: &str) -> Option<String> {
        let there = self.ctx.game.lang().has(key) || self.content.contains_key(key);
        there.then(|| self.get(key))
    }
}

/// `key`'s text from `ui` (when the UI has the key) or `content`, with
/// `{game}` filled.
pub fn pick(ui: Option<&str>, content: &BTreeMap<String, String>, key: &str) -> String {
    let text = ui
        .or_else(|| content.get(key).map(String::as_str))
        .unwrap_or(key);
    fill_game(text)
}

/// `text` with `{game}` replaced by the game's title.
pub fn fill_game(text: &str) -> String {
    if !text.contains('{') {
        return text.to_owned();
    }
    // check-text: not a data name, the game's title (`shuyi.ron`'s `app`)
    text.replace(GAME, APP.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    // check-text: not player text, test text
    const KEY: &str = "item.log_birch";

    #[test]
    fn ui_text_comes_first_then_the_contents() {
        // check-text: not player text, test text
        let content = BTreeMap::from([(KEY.to_owned(), "Birch log".to_owned())]);
        // check-text: not player text, test text
        assert_eq!(pick(Some("Logs"), &content, KEY), "Logs");
        // check-text: not player text, test text
        assert_eq!(pick(None, &content, KEY), "Birch log");
        // check-text: not player text, test text
        assert_eq!(pick(None, &BTreeMap::new(), "item.nail"), "item.nail");
    }

    #[test]
    fn the_title_fills_game() {
        // check-text: not player text, test text
        assert_eq!(
            fill_game("Welcome to {game}."),
            format!("Welcome to {}.", APP.name)
        );
    }

    #[test]
    fn a_ctx_reads_its_ui_keys() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::of(&ctx);
        // check-text: not player text, a key
        assert_eq!(text.get("title.name"), ctx.text("title.name"));
        // check-text: not player text, a key
        assert_eq!(text.get("skill.nothing_yet"), "skill.nothing_yet");
    }
}
