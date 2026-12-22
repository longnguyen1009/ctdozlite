//! Candidate index for deduplicating stored rows while hydrating a thread
//! (`store::MessageStore::hydrate_thread_rows`).
//!
//! Hydration compared every stored row with every message already built (`iter().find`), which
//! is quadratic: re-reading a 10 300-row window took seconds on the worker. The index narrows a
//! lookup to the messages that share an identity key with the row or have the same text, direction
//! and a close timestamp. The caller still applies its exact match rule to those candidates in
//! position order, so the message chosen is the one the linear scan would have chosen.
//!
//! The candidate set is a superset of the matches as long as every rule the caller applies
//! implies one of: same storage id, same client id, `id == client id`, `id == "out_" + client id`,
//! `client id == id`, or same trimmed text + direction + [`hydrate_ts_close`] timestamps.
//! [`crate::store::hydrate_row_matches`] and [`crate::store::hydrate_tombstone_matches`] do.

use std::collections::HashMap;

use crate::chat::ChatMessage;

/// Timestamps (ms) that hydration treats as the same send: equal, or both set and < 5 s apart.
pub fn hydrate_ts_close(a: i64, b: i64) -> bool {
    a == b || (a != 0 && b != 0 && a.abs_diff(b) < 5000)
}

/// Positions in a thread's message list, keyed by what hydration matches on.
#[derive(Debug, Default)]
pub struct HydrateMatchIndex {
    by_storage_id: HashMap<String, Vec<usize>>,
    by_id: HashMap<String, Vec<usize>>,
    by_cli: HashMap<String, Vec<usize>>,
    /// Trimmed text, split by direction: `[incoming, outgoing]`.
    by_text: [HashMap<String, Vec<usize>>; 2],
}

impl HydrateMatchIndex {
    /// Index `messages` as they are now; positions are their indices.
    pub fn new(messages: &[ChatMessage]) -> Self {
        let mut index = Self::default();
        for (pos, message) in messages.iter().enumerate() {
            index.insert(pos, message);
        }
        index
    }

    /// Register the message at `pos` under its current keys. Call it for every pushed message
    /// and again after a merge changes a message's id, client id or text: keys it no longer has
    /// stay behind and only add candidates, which the caller's rule then rejects.
    pub fn insert(&mut self, pos: usize, message: &ChatMessage) {
        add_key(&mut self.by_storage_id, message.storage_message_id(), pos);
        add_key(&mut self.by_id, &message.id, pos);
        add_key(&mut self.by_cli, &message.client_message_id, pos);
        let positions = self.by_text[usize::from(message.is_outgoing)]
            .entry(message.text.trim().to_owned())
            .or_default();
        if positions.last() != Some(&pos) {
            positions.push(pos);
        }
    }

    /// Positions registered under the trimmed `text` for one direction (for tests and diagnostics).
    pub fn text_positions(&self, is_outgoing: bool, text: &str) -> &[usize] {
        self.by_text[usize::from(is_outgoing)]
            .get(text.trim())
            .map_or(&[], Vec::as_slice)
    }

    /// Position of the first message in `messages` that `matches` accepts for the row `cm`,
    /// looking only at candidates. Same result as `messages.iter().position(matches)` when
    /// `matches` obeys the rules in the module docs.
    pub fn first_match(
        &self,
        messages: &[ChatMessage],
        cm: &ChatMessage,
        mut matches: impl FnMut(&ChatMessage) -> bool,
    ) -> Option<usize> {
        let mut candidates: Vec<usize> = Vec::new();
        let mut take = |map: &HashMap<String, Vec<usize>>, key: &str| {
            if let Some(found) = (!key.is_empty()).then(|| map.get(key)).flatten() {
                candidates.extend_from_slice(found);
            }
        };
        let cli = cm.client_message_id.as_str();
        take(&self.by_storage_id, &cm.id);
        take(&self.by_cli, &cm.id);
        take(&self.by_cli, cli);
        take(&self.by_id, cli);
        if !cli.is_empty() {
            take(&self.by_id, &format!("out_{cli}"));
        }
        if let Some(same_text) = self.by_text[usize::from(cm.is_outgoing)].get(cm.text.trim()) {
            candidates.extend(same_text.iter().copied().filter(|&pos| {
                messages
                    .get(pos)
                    .is_some_and(|m| hydrate_ts_close(m.ts, cm.ts))
            }));
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .into_iter()
            .find(|&pos| messages.get(pos).is_some_and(&mut matches))
    }
}

fn add_key(map: &mut HashMap<String, Vec<usize>>, key: &str, pos: usize) {
    if key.is_empty() {
        return;
    }
    let positions = map.entry(key.to_owned()).or_default();
    if positions.last() != Some(&pos) {
        positions.push(pos);
    }
}
