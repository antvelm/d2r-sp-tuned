//! What can be edited in settings.toml: every field, its limits, and the per-part presets
//! (mirrors PRESETS in tools/runes.py, tools/loot.py and tools/uniques.py).

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool { default: bool },
    Choice { options: &'static [&'static str], default: &'static str },
    Int { min: i64, max: i64, step: i64, big: i64, default: i64 },
    Float { min: f64, max: f64, step: f64, big: f64, decimals: u32, default: f64 },
    Text { default: &'static str },
    /// Array of strings edited as comma-separated text.
    StrList,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub section: &'static str, // "" = top level
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// Only used when the section's preset is "custom".
    pub custom_only: bool,
}

pub const PRESET_OPTIONS: &[&str] = &["mild", "sp", "generous", "custom"];

const fn f(section: &'static str, key: &'static str, label: &'static str, help: &'static str, kind: Kind) -> Field {
    Field { section, key, label, help, kind, custom_only: false }
}
const fn c(section: &'static str, key: &'static str, label: &'static str, help: &'static str, kind: Kind) -> Field {
    Field { section, key, label, help, kind, custom_only: true }
}
const fn on(default: bool) -> Kind {
    Kind::Bool { default }
}
const fn int(min: i64, max: i64, step: i64, big: i64, default: i64) -> Kind {
    Kind::Int { min, max, step, big, default }
}
const PRESET: Kind = Kind::Choice { options: PRESET_OPTIONS, default: "sp" };

pub const FIELDS: &[Field] = &[
    // ---- setup
    f("", "game_dir", "Game folder", "Where Diablo II: Resurrected is installed. The mod is written to <game folder>/mods/<mod name>. On the Deck it is inside the Proton prefix: use Detect.", Kind::Text { default: "" }),
    f("", "mod_name", "Mod name", "Folder name under mods/. Launch the game with -mod <name> -txt.", Kind::Text { default: "SPTuned" }),
    f("", "savepath", "Save folder", "\"../\" uses your normal offline characters, \"SPTuned/\" keeps a separate set just for the mod.", Kind::Choice { options: &["../", "SPTuned/"], default: "../" }),
    f("", "vanilla_excel", "Vanilla tables", "Extracted vanilla tables (tools/casc_extract.py), relative to the repo.", Kind::Text { default: "reference/data/global/excel" }),
    // ---- runes
    f("runes", "enabled", "Runes", "High runes become reachable. No rune drops less often than vanilla from any source.", on(true)),
    f("runes", "preset", "Rune preset", "mild ~1 Ber per 40 h of Hell farming, sp ~1 per 12 h (recommended), generous ~1 per 6 h, custom uses the values below.", PRESET),
    c("runes", "rune_mult", "Rune share", "How much bigger the rune slice of gem/jewelry/rune drops is (1 = vanilla).", int(1, 64, 1, 4, 12)),
    c("runes", "curve_q", "Rune curve q", "Each rune is q times rarer than the one below it (1.00 = keep the vanilla ladder). Lower = high runes more common.", Kind::Float { min: 1.0, max: 1.5, step: 0.01, big: 0.05, decimals: 2, default: 1.12 }),
    f("runes", "countess_vanilla_floor", "Countess vanilla floor", "Countess keeps her exact vanilla rune drops and gets extra rolls on the new curve.", on(true)),
    f("runes", "countess_bonus_rolls", "Countess bonus rolls", "Extra rune rolls for the Countess on the new curve.", int(0, 5, 1, 1, 1)),
    // ---- loot
    f("loot", "enabled", "Loot", "Chase items tuned for solo play: uber keys, Ancient Statues, Sunder Charms, SoJ and endgame jewelry, Rainbow Facets.", on(true)),
    f("loot", "preset", "Loot preset", "sp: keys 1 in 3 runs, statues 1 in 9, SoJ ~every 11 h, facet ~every 5 h. custom uses the values below.", PRESET),
    c("loot", "uber_keys_mult", "Uber keys x", "Key of Terror / Hate / Destruction drop weight (1 = vanilla).", int(1, 20, 1, 2, 4)),
    c("loot", "ancient_statue_mult", "Ancient Statues x", "Colossal Summit statues from Hell act bosses (1 = vanilla).", int(1, 20, 1, 2, 3)),
    c("loot", "sunder_mult", "Sunder Charms x", "Latent Sunder Charms from Heralds (1 = vanilla; other Herald drops get slightly rarer).", int(1, 20, 1, 2, 4)),
    c("loot", "sunder_even_types", "Even Sunder types", "All six Sunder types equally likely.", on(true)),
    c("loot", "essence_mult", "Essences x", "Token of Absolution essences (1 = vanilla).", int(1, 10, 1, 1, 2)),
    c("loot", "jewelry_mult", "Jewelry x", "More rings/amulets/jewels/charms; gems and runes unchanged (1 = vanilla).", int(1, 10, 1, 1, 2)),
    c("loot", "jewelry_unique_mod", "Jewelry unique odds", "0..1024: higher = jewelry more often unique (a unique jewel at ilvl 85+ is a Rainbow Facet). 0 = vanilla.", int(0, 1024, 8, 64, 1000)),
    c("loot", "jewelry_set_mod", "Jewelry set odds", "0..1024: same for set rings/amulets. 0 = vanilla.", int(0, 1024, 8, 64, 896)),
    c("loot", "chase_jewelry_rarity", "Chase jewelry rarity", "SoJ, Bul-Kathos, Mara's, Highlord's... picked more often among uniques.", on(true)),
    // ---- uniques
    f("uniques", "enabled", "Uniques", "63 commonly used uniques get an extra roll on every equipment-dropping monster, at its level.", on(true)),
    f("uniques", "preset", "Uniques preset", "Hell lvl-85 farming, each listed unique about once every: mild 60 h, sp 25 h, generous 10 h (vanilla 230-8,000 h).", PRESET),
    c("uniques", "hours_per_item", "Hours per unique", "Target hours of Hell farming per listed unique.", int(1, 500, 1, 10, 25)),
    f("uniques", "extra", "Extra uniques", "More uniques by their uniqueitems.txt index, comma separated (e.g. Giantskull). Steam+X opens the keyboard.", Kind::StrList),
    // ---- bosses
    f("bosses", "enabled", "Bosses", "Duriel, Mephisto, Diablo and Baal drop as on the first (quest) kill every time.", on(true)),
    f("bosses", "keep_ancient_statues", "Keep statue drops", "Keep the expansion's Ancient Statue drops at vanilla rates.", on(true)),
    // ---- mercs
    f("mercs", "enabled", "Mercs", "Cheaper mercenary revive.", on(true)),
    f("mercs", "revive_cost_fraction", "Revive cost", "Revive price as a fraction of vanilla (0.20 = one fifth, 1.00 = vanilla).", Kind::Float { min: 0.0, max: 1.0, step: 0.05, big: 0.25, decimals: 2, default: 0.2 }),
    // ---- base mf
    f("base_mf", "enabled", "Base MF", "Built-in Magic Find for every character, so you can wear your strongest gear.", on(true)),
    f("base_mf", "mode", "MF mode", "additive: +MF added to what you wear (shows on the character screen). table: drop odds rewritten, multiplies with worn MF (stronger).", Kind::Choice { options: &["additive", "table"], default: "additive" }),
    f("base_mf", "magic_find", "Magic Find %", "Built-in MF for every character. 100 alone: uniques x1.7, sets x1.8, rares x1.85, magic x2.", int(0, 1000, 10, 50, 100)),
    // ---- perfect rolls
    f("perfect", "enabled", "Perfect rolls", "Every property on a newly generated item rolls its maximum (port of Perfect Drops). Items you already have keep their rolls.", on(true)),
    f("perfect", "affix_tiers", "Affix tiers", "perfect: only the best tier of an affix the item level allows (no +10 life on an ilvl 85 item). equal: every tier equally likely. normal: vanilla tier odds, only the value is maxed.", Kind::Choice { options: &["perfect", "equal", "normal"], default: "perfect" }),
    f("perfect", "unique", "Unique items", "Unique item properties roll their max.", on(true)),
    f("perfect", "set", "Set items", "Set item properties roll their max.", on(true)),
    f("perfect", "magic_rare", "Magic & rare affixes", "Prefixes and suffixes on magic, rare and crafted items roll their max (affix tiers above apply).", on(true)),
    f("perfect", "superior", "Superior bonuses", "Superior (high quality) bases always get their top bonus to damage, defense or durability.", on(true)),
    f("perfect", "runeword", "Runewords", "Runeword properties roll their max (e.g. Spirit's cast rate, Insight's Meditation level).", on(true)),
    f("perfect", "crafted", "Crafted items", "Horadric Cube crafts: the recipe's own fixed mods roll their max.", on(true)),
    f("perfect", "auto_affixes", "Automatic affixes", "Built-in mods of class items and some bases roll their max (affix tiers above apply).", on(true)),
    f("perfect", "property_groups", "Property groups", "Random property groups (propertygroups.txt, used by some newer items) roll their max.", on(true)),
    // ---- item level
    f("item_level", "enabled", "Item level", "Shows the item level in the item name, e.g. \"Mancatcher (82)\" (port of Show Item Level). Display only, drops unchanged.", on(true)),
    f("item_level", "weapons", "Weapons", "Weapons show their item level (throwing potions excluded).", on(true)),
    f("item_level", "armor", "Armor", "Body armor, helms, shields, gloves, boots and belts show their item level.", on(true)),
    f("item_level", "jewelry", "Rings & amulets", "Rings and amulets show their item level.", on(true)),
    f("item_level", "charms", "Charms", "Small, large and grand charms show their item level.", on(true)),
    f("item_level", "jewels", "Jewels", "Jewels show their item level (ilvl 85+ unique jewels are Rainbow Facets).", on(true)),
    // ---- stash / cube
    f("stash", "enabled", "Bigger stash", "Every stash tab is 16x13 instead of 10x10 (port of Expanded Stash; a data mod can't add more tabs). Items in the extra space can be lost if the save is opened without it: empty that space before turning it off.", on(true)),
    f("stash", "advanced_tabs", "Gems/Materials/Runes", "merge: olegbl's layout, all three on one page. keep: the three 3.x tabs stay as they are, on the bigger panel.", Kind::Choice { options: &["merge", "keep"], default: "merge" }),
    f("cube", "enabled", "Bigger cube", "Horadric Cube is 6x4 instead of 3x4 (port of Expanded Cube). Empty the extra columns before turning it off.", on(true)),
];

pub fn field(section: &str, key: &str) -> &'static Field {
    FIELDS
        .iter()
        .find(|f| f.section == section && f.key == key)
        .unwrap_or_else(|| panic!("no field {section}.{key}"))
}

/// Value a custom-only field has under a named preset (None for "custom").
pub fn preset_value(section: &str, preset: &str, key: &str) -> Option<PVal> {
    use PVal::*;
    let i = match preset {
        "mild" => 0,
        "sp" => 1,
        "generous" => 2,
        _ => return None,
    };
    Some(match (section, key) {
        ("runes", "rune_mult") => I([8, 12, 16][i]),
        ("runes", "curve_q") => F([1.16, 1.12, 1.10][i]),
        ("loot", "uber_keys_mult") => I([2, 4, 8][i]),
        ("loot", "ancient_statue_mult") => I([2, 3, 5][i]),
        ("loot", "sunder_mult") => I([2, 4, 8][i]),
        ("loot", "sunder_even_types") => B([false, true, true][i]),
        ("loot", "essence_mult") => I([1, 2, 3][i]),
        ("loot", "jewelry_mult") => I([1, 2, 3][i]),
        ("loot", "jewelry_unique_mod") => I([992, 1000, 1008][i]),
        ("loot", "jewelry_set_mod") => I([768, 896, 960][i]),
        ("loot", "chase_jewelry_rarity") => B(true),
        ("uniques", "hours_per_item") => I([60, 25, 10][i]),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug)]
pub enum PVal {
    B(bool),
    I(i64),
    F(f64),
}

pub const PARTS: &[(&str, &str)] = &[
    ("runes", "Runes"),
    ("loot", "Loot"),
    ("uniques", "Uniques"),
    ("bosses", "Bosses"),
    ("mercs", "Mercs"),
    ("base_mf", "Base MF"),
    ("perfect", "Perfect rolls"),
    ("item_level", "Item level"),
    ("stash", "Bigger stash"),
    ("cube", "Bigger cube"),
];

/// Built-in whole-mod presets: (name, description, [(section, key, value)]).
pub struct BuiltinProfile {
    pub name: &'static str,
    pub help: &'static str,
    pub values: &'static [(&'static str, &'static str, PVal)],
    pub presets: &'static [(&'static str, &'static str)],
}

use PVal::*;
pub const BUILTIN_PROFILES: &[BuiltinProfile] = &[
    BuiltinProfile {
        name: "SP (recommended)",
        help: "Every part on at the sp preset: ~1 Ber per 12 h, uber keys 1 in 3 runs, each chase unique ~25 h. Base MF 100, merc revive 1/5, perfect rolls, item level shown.",
        values: &[
            ("runes", "enabled", B(true)), ("loot", "enabled", B(true)), ("uniques", "enabled", B(true)),
            ("bosses", "enabled", B(true)), ("mercs", "enabled", B(true)), ("base_mf", "enabled", B(true)),
            ("perfect", "enabled", B(true)), ("item_level", "enabled", B(true)),
            ("mercs", "revive_cost_fraction", F(0.2)), ("base_mf", "magic_find", I(100)),
        ],
        presets: &[("runes", "sp"), ("loot", "sp"), ("uniques", "sp")],
    },
    BuiltinProfile {
        name: "Mild",
        help: "Every part on at the mild preset: ~1 Ber per 40 h, each chase unique ~60 h. Base MF 50, merc revive 1/2, perfect rolls, item level shown.",
        values: &[
            ("runes", "enabled", B(true)), ("loot", "enabled", B(true)), ("uniques", "enabled", B(true)),
            ("bosses", "enabled", B(true)), ("mercs", "enabled", B(true)), ("base_mf", "enabled", B(true)),
            ("perfect", "enabled", B(true)), ("item_level", "enabled", B(true)),
            ("mercs", "revive_cost_fraction", F(0.5)), ("base_mf", "magic_find", I(50)),
        ],
        presets: &[("runes", "mild"), ("loot", "mild"), ("uniques", "mild")],
    },
    BuiltinProfile {
        name: "Generous",
        help: "Every part on at the generous preset: ~1 Ber per 6 h, each chase unique ~10 h. Base MF 200, merc revive 1/10, perfect rolls, item level shown.",
        values: &[
            ("runes", "enabled", B(true)), ("loot", "enabled", B(true)), ("uniques", "enabled", B(true)),
            ("bosses", "enabled", B(true)), ("mercs", "enabled", B(true)), ("base_mf", "enabled", B(true)),
            ("perfect", "enabled", B(true)), ("item_level", "enabled", B(true)),
            ("mercs", "revive_cost_fraction", F(0.1)), ("base_mf", "magic_find", I(200)),
        ],
        presets: &[("runes", "generous"), ("loot", "generous"), ("uniques", "generous")],
    },
    BuiltinProfile {
        name: "QoL only",
        help: "Drops stay vanilla (runes, loot, uniques, bosses, perfect rolls off). Only cheap merc revive (1/5), +100 base MF and item level in names.",
        values: &[
            ("runes", "enabled", B(false)), ("loot", "enabled", B(false)), ("uniques", "enabled", B(false)),
            ("bosses", "enabled", B(false)), ("mercs", "enabled", B(true)), ("base_mf", "enabled", B(true)),
            ("perfect", "enabled", B(false)), ("item_level", "enabled", B(true)),
            ("mercs", "revive_cost_fraction", F(0.2)), ("base_mf", "magic_find", I(100)),
        ],
        presets: &[],
    },
    BuiltinProfile {
        name: "Mod off (vanilla)",
        help: "Every part disabled. Building removes all changed tables, so the mod plays exactly like vanilla. Empty the extra stash and cube space first.",
        values: &[
            ("runes", "enabled", B(false)), ("loot", "enabled", B(false)), ("uniques", "enabled", B(false)),
            ("bosses", "enabled", B(false)), ("mercs", "enabled", B(false)), ("base_mf", "enabled", B(false)),
            ("perfect", "enabled", B(false)), ("item_level", "enabled", B(false)),
            ("stash", "enabled", B(false)), ("cube", "enabled", B(false)),
        ],
        presets: &[],
    },
];

/// Display names of the chase uniques (CHASE in tools/uniques.py, built into the app).
pub fn chase_uniques() -> Vec<String> {
    crate::build::uniques::CHASE.iter().map(|(n, _)| n.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_and_switches_match_the_build() {
        for (section, _) in PARTS {
            field(section, "enabled");
        }
        for k in crate::build::perfect::SWITCHES {
            assert!(matches!(field("perfect", k).kind, Kind::Bool { default: true }), "perfect.{k}");
        }
        for k in crate::build::small::ITEM_LEVEL_SWITCHES {
            assert!(matches!(field("item_level", k).kind, Kind::Bool { default: true }), "item_level.{k}");
        }
        match field("perfect", "affix_tiers").kind {
            Kind::Choice { options, default } => {
                assert_eq!(options, crate::build::perfect::TIERS);
                assert_eq!(default, "perfect");
            }
            _ => panic!("affix_tiers is not a choice"),
        }
    }
}
