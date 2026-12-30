//! What the Almanac's search finds, as rows. A dish to discover is never
//! found, nor counted.

use super::{Almanac, Entry, Row, name};
use crate::text::Text;
use rules::Sim;

impl Almanac {
    /// The pages whose name has every word of `query`: those that begin with
    /// it first, then by name; at most `most`. An empty search finds nothing.
    pub fn search(&self, sim: &Sim, query: &str, most: usize, text: &Text<'_>) -> Vec<Row> {
        self.find(sim, (query, most), text, |_| true).0
    }

    /// What the screen lists, and how many more there are. How a thing is made
    /// is on its own page: a recipe of the same name isn't found beside it.
    pub fn found(&self, sim: &Sim, query: &str, most: usize, text: &Text<'_>) -> (Vec<Row>, usize) {
        let own = |entry: Entry| {
            let Entry::Recipe(action) = entry else {
                return true;
            };
            let first = sim.content.actions.get(action).outputs.first();
            let same = |item| name(&sim.content, Entry::Item(item), text);
            first.is_none_or(|made| same(made.item) != name(&sim.content, entry, text))
        };
        self.find(sim, (query, most), text, own)
    }

    fn find(
        &self,
        sim: &Sim,
        (query, most): (&str, usize),
        text: &Text<'_>,
        wanted: impl Fn(Entry) -> bool,
    ) -> (Vec<Row>, usize) {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return (Vec::new(), 0);
        }
        let words: Vec<&str> = query.split_whitespace().collect();
        let open = self.entries().filter(|e| !self.secret(sim, *e));
        let mut found: Vec<(bool, String, Entry)> = open
            .filter_map(|entry| {
                let name = name(&sim.content, entry, text).to_lowercase();
                let all = words.iter().all(|word| name.contains(word));
                (all && wanted(entry)).then(|| (!name.starts_with(&query), name, entry))
            })
            .collect();
        found.sort_unstable();
        let left = found.len().saturating_sub(most);
        // cut: how many more there are is said.
        let first = found.into_iter().take(most);
        let rows = first.map(|(.., entry)| self.row(sim, entry, text));
        (rows.collect(), left)
    }
}
