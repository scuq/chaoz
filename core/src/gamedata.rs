//! The game data of nyx24 in a profile note (F123, ADR-050).
//!
//! - A profile note has the tag `#nyx24/profile` and is an outline. Its top items are the
//!   sections Character, Build goal, Equipped, Inventory, Skills, Paragon and History.
//! - Each game item, skill, goal or paragon board is one item below a section: a short title
//!   line and one fenced block ```nyx24 with JSON. The agents, the view of the web client and
//!   nyx24 read the same block.
//! - `check_block` checks the JSON against the schema of version 1 and names the field of an
//!   error. `settle_slots` moves an item of Equipped that a newer item of the same slot replaced
//!   under History, so that a compare has the old values.
//! - A rules note has the tag `#nyx24/rules` and holds the rules of one game (F130): each top
//!   item is one season with one block of type `rules`, the damage constants and formulas of
//!   the Nyktikon of nyx24. chaoz checks the shape of the block; nyx24 checks the ranges.

use crate::{ItemId, Position, Result, Store};
use serde_json::{Map, Value};

/// The tag of a profile note of nyx24.
pub const PROFILE_TAG: &str = "nyx24/profile";
/// The tag of a rules note of nyx24: the rules of the seasons of one game (F130).
pub const RULES_TAG: &str = "nyx24/rules";
/// The tag of the inbox note of the captures (ADR-050).
pub const INBOX_TAG: &str = "nyx24/inbox";
/// The version of the schema of a block.
pub const SCHEMA_VERSION: u64 = 1;
/// The start of a block of game data in a text.
pub const FENCE: &str = "```nyx24";
/// The sections of a profile note, in order.
pub const SECTIONS: [&str; 7] = ["Character", "Build goal", "Equipped", "Inventory", "Skills", "Paragon", "History"];
/// The slots of an item.
pub const SLOTS: [&str; 12] = ["helm", "chest", "gloves", "pants", "boots", "amulet", "ring1", "ring2", "weapon", "offhand", "weapon2", "weapon3"];
/// The rarities of an item.
pub const RARITIES: [&str; 6] = ["common", "magic", "rare", "legendary", "unique", "mythic"];
/// The kinds of a skill.
pub const SKILL_KINDS: [&str; 3] = ["active", "passive", "key_passive"];
/// The kinds of a block.
pub const KINDS: [&str; 6] = ["character", "goal", "item", "skill", "paragon", "rules"];
/// The constants of a block of type rules: each one is a number, and each one is necessary.
pub const RULES_CONSTANTS: [&str; 10] = [
    "main_stat_per_point",
    "base_crit_chance",
    "base_crit_damage",
    "crit_chance_cap",
    "vulnerable_base",
    "overpower_chance",
    "overpower_base",
    "armor_cap",
    "armor_max_dr",
    "resist_cap",
];
/// The keys of the damage buckets of a block of type rules.
pub const BUCKETS: [&str; 8] = ["weapon", "main", "additive", "vulnerable", "crit", "overpower", "multiplier", "speed"];

/// The JSON of each block ```nyx24 in a text, with its start in bytes. A block ```nyx24-capture
/// is no block of a profile.
pub fn blocks(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(FENCE) {
        let start = at + i;
        let after = &text[start + FENCE.len()..];
        let line_end = after.find('\n').unwrap_or(after.len());
        at = start + FENCE.len();
        // Only a fence at the start of a line, with nothing after the word.
        if (start > 0 && !text[..start].ends_with('\n')) || !after[..line_end].trim().is_empty() {
            continue;
        }
        let body = &after[(line_end + 1).min(after.len())..];
        let end = body.find("\n```").map_or(body.len(), |e| e);
        out.push((start, &body[..end]));
        at = start + FENCE.len() + line_end + 1 + end;
    }
    out
}

/// An item on one line, `Title ```nyx24 {json}```` as in a line of add_items, in the form with
/// the block on its own lines. Any other text stays as it is.
pub fn expand_inline(text: &str) -> String {
    let Some(at) = text.find(FENCE).filter(|_| !text.contains('\n')) else { return text.to_string() };
    let rest = &text[at + FENCE.len()..];
    if !rest.starts_with([' ', '{']) {
        return text.to_string();
    }
    let json = rest.trim().trim_end_matches('`').trim();
    let title = text[..at].trim();
    format!("{title}\n{FENCE}\n{json}\n```")
}

/// Checks each block of the text. The error names the block and the field.
pub fn check_text(text: &str) -> std::result::Result<(), String> {
    for (n, (_, body)) in blocks(text).into_iter().enumerate() {
        let v: Value = serde_json::from_str(body.trim()).map_err(|e| format!("nyx24 block {}: not valid JSON: {e}", n + 1))?;
        check_block(&v).map_err(|e| format!("nyx24 block {}: {e}", n + 1))?;
    }
    Ok(())
}

/// The first block of the text as JSON, if it is valid.
pub fn block(text: &str) -> Option<Value> {
    let (_, body) = blocks(text).into_iter().next()?;
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    check_block(&v).ok()?;
    Some(v)
}

/// Checks one block against the schema of version 1.
pub fn check_block(v: &Value) -> std::result::Result<(), String> {
    let o = v.as_object().ok_or("the block is not a JSON object")?;
    if let Some(ver) = o.get("v")
        && ver.as_u64() != Some(SCHEMA_VERSION)
    {
        return Err(format!("field v: the schema version is {SCHEMA_VERSION}"));
    }
    let kind = o.get("type").and_then(Value::as_str).ok_or_else(|| format!("field type: necessary, one of {}", KINDS.join(", ")))?;
    let fields: &[(&str, Kind)] = match kind {
        "character" => &[
            ("name", Kind::Text),
            ("class", Kind::Text),
            ("game", Kind::Text),
            ("id", Kind::Text),
            ("level", Kind::Int(1, 100)),
            ("paragon_level", Kind::Int(0, 1000)),
            ("world_tier", Kind::Int(1, 10)),
            ("season", Kind::Text),
            ("time", Kind::Text),
        ],
        "goal" => &[
            ("name", Kind::Text),
            ("guide", Kind::Text),
            ("affixes", Kind::List(&Kind::Wanted)),
            ("stats", Kind::List(&Kind::Stat)),
            ("time", Kind::Text),
        ],
        "item" => &[
            ("slot", Kind::OneOf(&SLOTS)),
            ("name", Kind::Text),
            ("rarity", Kind::OneOf(&RARITIES)),
            ("item_power", Kind::Int(1, 1000)),
            ("implicits", Kind::List(&Kind::Affix)),
            ("affixes", Kind::List(&Kind::Affix)),
            ("tempers", Kind::List(&Kind::Affix)),
            ("aspect", Kind::Aspect),
            ("sockets", Kind::List(&Kind::Text)),
            ("masterwork", Kind::Int(0, 12)),
            ("source", Kind::Text),
            ("time", Kind::Text),
            ("replaced", Kind::Text),
        ],
        "skill" => &[
            ("name", Kind::Text),
            ("kind", Kind::OneOf(&SKILL_KINDS)),
            ("rank", Kind::Int(0, 50)),
            ("bar", Kind::Int(1, 6)),
            ("upgrades", Kind::List(&Kind::Text)),
            ("source", Kind::Text),
            ("time", Kind::Text),
        ],
        "paragon" => &[
            ("board", Kind::Text),
            ("order", Kind::Int(1, 10)),
            ("glyph", Kind::Text),
            ("glyph_level", Kind::Int(0, 100)),
            ("nodes", Kind::List(&Kind::Text)),
            ("time", Kind::Text),
        ],
        "rules" => &[
            ("game", Kind::Text),
            ("season", Kind::Text),
            ("name", Kind::Text),
            ("patch", Kind::Text),
            ("start", Kind::Text),
            ("status", Kind::Text),
            ("researched", Kind::Text),
            ("by", Kind::Text),
            ("time", Kind::Text),
            ("constants", Kind::Constants),
            ("main_stat", Kind::MapOf(&Kind::Text)),
            ("buckets", Kind::List(&Kind::Bucket)),
            ("stat_bucket", Kind::MapOf(&Kind::Text)),
            ("steps", Kind::MapOf(&Kind::Number)),
            ("notes", Kind::List(&Kind::Text)),
            ("sources", Kind::List(&Kind::Source)),
        ],
        other => return Err(format!("field type: {other} is not one of {}", KINDS.join(", "))),
    };
    let required: &[&str] = match kind {
        "character" => &["class"],
        "item" => &["slot", "name", "rarity"],
        "paragon" => &["board"],
        "rules" => &["game", "season", "constants"],
        _ => &["name"],
    };
    for r in required {
        if !o.contains_key(*r) {
            return Err(format!("field {r}: necessary for a block of type {kind}"));
        }
    }
    for (k, value) in o {
        if k == "v" || k == "type" {
            continue;
        }
        let Some((_, want)) = fields.iter().find(|(f, _)| f == k) else {
            let names: Vec<&str> = fields.iter().map(|(f, _)| *f).collect();
            return Err(format!("field {k}: not a field of type {kind} (the fields: {})", names.join(", ")));
        };
        want.check(value).map_err(|e| format!("field {k}{e}"))?;
    }
    Ok(())
}

/// The shape of a value of the schema.
enum Kind {
    Text,
    Int(i64, i64),
    OneOf(&'static [&'static str]),
    List(&'static Kind),
    /// `{ text, value, min, max, greater, stat }`: an affix, an implicit, or a temper. `stat` is
    /// the key of nyx24 for the calculation.
    Affix,
    /// `{ name, text }`.
    Aspect,
    /// `{ text, slot }`: an affix that the build goal wants.
    Wanted,
    /// `{ name, value }`: a stat that the build goal must reach.
    Stat,
    /// The constants of a block of type rules: each key of RULES_CONSTANTS, a number.
    Constants,
    /// `{ key, name, formula, text }`: a damage bucket of a block of type rules.
    Bucket,
    /// `{ title, url }`: a source of a block of type rules.
    Source,
    /// An object with any keys, each value of this kind.
    MapOf(&'static Kind),
    Number,
    NumberOrText,
    Bool,
}

impl Kind {
    /// The error starts with the path below the field, such as "[1].value: not a number".
    fn check(&self, v: &Value) -> std::result::Result<(), String> {
        match self {
            Kind::Text => v.as_str().map(|_| ()).ok_or_else(|| ": not a text".to_string()),
            Kind::Int(lo, hi) => match v.as_i64() {
                Some(n) if (*lo..=*hi).contains(&n) => Ok(()),
                Some(_) => Err(format!(": a whole number from {lo} to {hi}")),
                None => Err(": not a whole number".into()),
            },
            Kind::OneOf(list) => match v.as_str() {
                Some(t) if list.contains(&t) => Ok(()),
                _ => Err(format!(": one of {}", list.join(", "))),
            },
            Kind::List(k) => {
                let a = v.as_array().ok_or(": not a list")?;
                for (i, x) in a.iter().enumerate() {
                    k.check(x).map_err(|e| format!("[{i}]{e}"))?;
                }
                Ok(())
            }
            Kind::Affix => object(
                v,
                &[("text", &Kind::Text), ("value", &Kind::Number), ("min", &Kind::Number), ("max", &Kind::Number), ("greater", &Kind::Bool), ("stat", &Kind::Text)],
                &["text"],
            ),
            Kind::Aspect => object(v, &[("name", &Kind::Text), ("text", &Kind::Text), ("value", &Kind::Number)], &["name"]),
            Kind::Wanted => object(v, &[("text", &Kind::Text), ("slot", &Kind::OneOf(&SLOTS)), ("greater", &Kind::Bool)], &["text"]),
            Kind::Stat => object(v, &[("name", &Kind::Text), ("value", &Kind::NumberOrText)], &["name", "value"]),
            Kind::Constants => {
                let fields: Vec<(&str, &Kind)> = RULES_CONSTANTS.iter().map(|k| (*k, &Kind::Number)).collect();
                object(v, &fields, &RULES_CONSTANTS)
            }
            Kind::Bucket => object(
                v,
                &[("key", &Kind::OneOf(&BUCKETS)), ("name", &Kind::Text), ("formula", &Kind::Text), ("text", &Kind::Text)],
                &["key"],
            ),
            Kind::Source => object(v, &[("title", &Kind::Text), ("url", &Kind::Text)], &[]),
            Kind::MapOf(k) => {
                let o = v.as_object().ok_or(": not an object")?;
                for (key, x) in o {
                    k.check(x).map_err(|e| format!(".{key}{e}"))?;
                }
                Ok(())
            }
            Kind::Number => v.as_f64().map(|_| ()).ok_or_else(|| ": not a number".to_string()),
            Kind::NumberOrText => {
                if v.is_number() || v.is_string() {
                    Ok(())
                } else {
                    Err(": not a number or a text".into())
                }
            }
            Kind::Bool => v.as_bool().map(|_| ()).ok_or_else(|| ": not true or false".to_string()),
        }
    }
}

/// Checks an object with these fields, of which `required` are necessary.
fn object(v: &Value, fields: &[(&str, &Kind)], required: &[&str]) -> std::result::Result<(), String> {
    let o: &Map<String, Value> = v.as_object().ok_or(": not an object")?;
    for r in required {
        if !o.contains_key(*r) {
            return Err(format!(".{r}: necessary"));
        }
    }
    for (k, x) in o {
        let Some((_, want)) = fields.iter().find(|(f, _)| f == k) else {
            return Err(format!(".{k}: not a field here"));
        };
        want.check(x).map_err(|e| format!(".{k}{e}"))?;
    }
    Ok(())
}

impl Store {
    /// True if the note is an inbox note of nyx24: it has the tag `#nyx24/inbox`. Its images are
    /// temporary, so a device gets them only when the user asks for them (F127).
    pub fn is_inbox(&self, note: ItemId) -> Result<bool> {
        self.note_has_tag(note, INBOX_TAG)
    }

    /// True if the note is a profile note of nyx24: it has the tag `#nyx24/profile`.
    pub fn is_profile(&self, note: ItemId) -> Result<bool> {
        self.note_has_tag(note, PROFILE_TAG)
    }

    /// True if the note is a rules note of nyx24: it has the tag `#nyx24/rules` (F130).
    pub fn is_rules(&self, note: ItemId) -> Result<bool> {
        self.note_has_tag(note, RULES_TAG)
    }

    /// The section of a profile note with this title, a top item: its first line, case ignored.
    pub fn profile_section(&self, note: ItemId, title: &str) -> Result<Option<ItemId>> {
        for id in self.children(note)? {
            if section_title(&self.get(id)?.text).eq_ignore_ascii_case(title) {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// Moves each item of Equipped that a later item of the same slot replaced under History,
    /// with the time of the replace in the field `replaced` (F123). The later item is the one
    /// further down; an item with no valid block stays. Gives the items that moved.
    pub fn settle_slots(&mut self, note: ItemId, now: &str) -> Result<Vec<ItemId>> {
        let Some(equipped) = self.profile_section(note, "Equipped")? else { return Ok(Vec::new()) };
        let mut last: std::collections::HashMap<String, ItemId> = std::collections::HashMap::new();
        let mut old = Vec::new();
        for id in self.children(equipped)? {
            let Some(b) = block(&self.get(id)?.text) else { continue };
            if b["type"] != "item" {
                continue;
            }
            let slot = b["slot"].as_str().unwrap_or_default().to_string();
            if let Some(prev) = last.insert(slot, id) {
                old.push(prev);
            }
        }
        if old.is_empty() {
            return Ok(old);
        }
        self.batch(|s| {
            let history = match s.profile_section(note, "History")? {
                Some(h) => h,
                None => s.create(Position::LastIn(note), "History")?,
            };
            for &id in &old {
                let text = s.get(id)?.text;
                if let Some(new) = with_field(&text, "replaced", now) {
                    s.save_text(id, crate::TextChange::Replace(&new))?;
                }
                s.move_to(id, Position::FirstIn(history))?;
            }
            Ok(old.clone())
        })
    }
}

/// The title of a section: the first line without heading marks.
fn section_title(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim().trim_start_matches('#').trim()
}

/// The text with the field set in its first block, or None if it has no valid block.
fn with_field(text: &str, key: &str, value: &str) -> Option<String> {
    let (start, body) = blocks(text).into_iter().next()?;
    let mut v: Value = serde_json::from_str(body.trim()).ok()?;
    v.as_object_mut()?.insert(key.to_string(), Value::String(value.to_string()));
    let body_at = text[start..].find('\n')? + start + 1;
    let json = serde_json::to_string(&v).ok()?;
    Some(format!("{}{json}{}", &text[..body_at], &text[body_at + body.len()..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_block_is_checked_with_the_name_of_the_field() {
        let ring = json!({ "v": 1, "type": "item", "slot": "ring1", "name": "Band of Ember", "rarity": "legendary", "item_power": 925,
            "affixes": [{ "text": "+12.5% Critical Strike Chance", "value": 12.5, "min": 8, "max": 14, "greater": true }],
            "aspect": { "name": "Aspect of Control" } });
        assert_eq!(check_block(&ring), Ok(()));
        let mut bad = ring.clone();
        bad["affixes"][0]["value"] = json!("a lot");
        assert_eq!(check_block(&bad), Err("field affixes[0].value: not a number".into()));
        bad = ring.clone();
        bad["rarity"] = json!("epic");
        assert!(check_block(&bad).unwrap_err().starts_with("field rarity: one of common"));
        bad = ring.clone();
        bad.as_object_mut().unwrap().remove("slot");
        assert_eq!(check_block(&bad), Err("field slot: necessary for a block of type item".into()));
        bad = ring.clone();
        bad["itempower"] = json!(1);
        assert!(check_block(&bad).unwrap_err().starts_with("field itempower: not a field of type item"));
        assert_eq!(check_block(&json!({ "type": "skill", "name": "Fireball", "kind": "active", "rank": 5, "bar": 2 })), Ok(()));
        assert!(check_block(&json!({ "v": 2, "type": "skill", "name": "x" })).is_err());
    }

    /// F130: a block of type rules has the 10 constants as numbers, and the error names the field.
    #[test]
    fn a_rules_block_is_checked_with_the_name_of_the_field() {
        let rules = json!({ "v": 1, "type": "rules", "game": "Diablo IV", "season": "s12", "name": "Season of Slaughter", "patch": "2.4", "status": "chaoz",
            "researched": "2027-01-02T10:00:00Z", "by": "Claude",
            "constants": { "main_stat_per_point": 0.001, "base_crit_chance": 5, "base_crit_damage": 50, "crit_chance_cap": 100, "vulnerable_base": 20,
                "overpower_chance": 3, "overpower_base": 50, "armor_cap": 9230, "armor_max_dr": 85, "resist_cap": 70 },
            "main_stat": { "Sorcerer": "intelligence" },
            "buckets": [{ "key": "crit", "name": "Critical Strike", "formula": "1 + cd/100" }],
            "stat_bucket": { "damage": "additive" }, "steps": { "crit_chance": 1 },
            "notes": ["x"], "sources": [{ "title": "Patch notes", "url": "https://example.com" }] });
        assert_eq!(check_block(&rules), Ok(()));
        let mut bad = rules.clone();
        bad["constants"].as_object_mut().unwrap().remove("armor_cap");
        assert_eq!(check_block(&bad), Err("field constants.armor_cap: necessary".into()));
        bad = rules.clone();
        bad["constants"]["resist_cap"] = json!("70%");
        assert_eq!(check_block(&bad), Err("field constants.resist_cap: not a number".into()));
        bad = rules.clone();
        bad["constants"]["extra"] = json!(1);
        assert_eq!(check_block(&bad), Err("field constants.extra: not a field here".into()));
        bad = rules.clone();
        bad["buckets"][0]["key"] = json!("luck");
        assert!(check_block(&bad).unwrap_err().starts_with("field buckets[0].key: one of weapon"));
        bad = rules.clone();
        bad["steps"]["crit_chance"] = json!("one");
        assert_eq!(check_block(&bad), Err("field steps.crit_chance: not a number".into()));
        bad = rules.clone();
        bad.as_object_mut().unwrap().remove("season");
        assert_eq!(check_block(&bad), Err("field season: necessary for a block of type rules".into()));
        assert!(check_block(&json!({ "type": "law" })).unwrap_err().ends_with("paragon, rules"));
    }

    #[test]
    fn a_text_gives_its_blocks_and_not_a_capture() {
        let text = "Ring\n```nyx24\n{\"type\":\"item\",\"slot\":\"ring1\",\"name\":\"Band\",\"rarity\":\"rare\"}\n```\n```nyx24-capture\n{}\n```";
        assert_eq!(blocks(text).len(), 1);
        assert_eq!(check_text(text), Ok(()));
        assert_eq!(block(text).unwrap()["name"], "Band");
        assert!(check_text("x\n```nyx24\n{bad\n```").unwrap_err().starts_with("nyx24 block 1: not valid JSON"));
        let set = with_field(text, "replaced", "2027-01-01 10:00 UTC").unwrap();
        assert_eq!(block(&set).unwrap()["replaced"], "2027-01-01 10:00 UTC");
        assert!(set.ends_with("```nyx24-capture\n{}\n```"), "{set}");
        let one = expand_inline("Band ```nyx24 {\"type\":\"skill\",\"name\":\"x\"}```");
        assert_eq!(one, "Band\n```nyx24\n{\"type\":\"skill\",\"name\":\"x\"}\n```");
        assert_eq!(expand_inline("plain"), "plain");
    }
}
