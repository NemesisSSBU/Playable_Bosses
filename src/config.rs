use once_cell::sync::Lazy;
use serde::Deserialize;
use skyline::error::show_error;
use std::fs;
use std::process::exit;

#[derive(Deserialize, Debug)]
pub struct Options {
    #[serde(rename = "BOSS_HP_HUD")]
    pub boss_hp_hud: Option<bool>,
    #[serde(rename = "BOSS_HP_BAR")]
    pub boss_hp_bar: Option<bool>,
    #[serde(rename = "BOSS_STACKING")]
    pub boss_stacking: Option<bool>,
    #[serde(rename = "CINEMATIC_BOSS_ENTRY")]
    pub cinematic_boss_entry: Option<bool>,
    #[serde(rename = "PARTY_HP_SCALING")]
    pub party_hp_scaling: Option<bool>,
    #[serde(rename = "BOSS_FINAL_SMASH")]
    pub boss_final_smash: Option<bool>,
    #[serde(rename = "FULL_STUN_DURATION")]
    pub full_stun_duration: Option<bool>,
    #[serde(rename = "GIGA_BOWSER_NORMAL")]
    pub giga_bowser_normal: Option<bool>,
    #[serde(rename = "GIGA_BOWSER_FAST")]
    pub giga_bowser_fast: Option<bool>,
    #[serde(rename = "WOL_MASTER_HAND_NORMAL")]
    pub wol_master_hand_normal: Option<bool>,
    #[serde(rename = "CUSTOM_CSS")]
    pub custom_css: Option<bool>,
    #[serde(rename = "BOSS_RESPAWN")]
    pub boss_respawn: Option<bool>,
    #[serde(rename = "BOSS_DIFFICULTY")]
    pub boss_difficulty: Option<f32>,
    #[serde(rename = "DEBUG_BOSS_LOGS")]
    pub debug_boss_logs: Option<bool>,
    #[serde(rename = "DEBUG_AMIIBO_NRO_TRACE")]
    pub debug_amiibo_nro_trace: Option<bool>,
    #[serde(rename = "DEBUG_AMIIBO_NRO_SYMBOLS")]
    pub debug_amiibo_nro_symbols: Option<bool>,
    #[serde(rename = "DETECT_CHARACTER_NAME")]
    pub detect_character_name: Option<bool>,
    /// Exposes the item-backed bosses through one consolidated `BOSSES` CSS
    /// entry instead of one row per boss. Defaults to false, which preserves
    /// the existing per-boss CSS behavior exactly. Giga Bowser remains a
    /// separate fighter; Galleom is the Ganon color's secondary choice.
    #[serde(rename = "CONDENSE_BOSSES_INTO_SINGLE_SLOT")]
    pub condense_bosses_into_single_slot: Option<bool>,

    #[serde(rename = "MASTER_HAND_CSS")]
    pub master_hand_css: Option<bool>,
    #[serde(rename = "CRAZY_HAND_CSS")]
    pub crazy_hand_css: Option<bool>,
    #[serde(rename = "DHARKON_CSS")]
    pub dharkon_css: Option<bool>,
    #[serde(rename = "GALEEM_CSS")]
    pub galeem_css: Option<bool>,
    #[serde(rename = "MARX_CSS")]
    pub marx_css: Option<bool>,
    #[serde(rename = "GIGA_BOWSER_CSS")]
    pub giga_bowser_css: Option<bool>,
    #[serde(rename = "GANON_CSS")]
    pub ganon_css: Option<bool>,
    #[serde(rename = "DRACULA_CSS")]
    pub dracula_css: Option<bool>,
    #[serde(rename = "RATHALOS_CSS")]
    pub rathalos_css: Option<bool>,
    #[serde(rename = "GALLEOM_CSS")]
    pub galleom_css: Option<bool>,
    #[serde(rename = "WOL_MASTER_HAND_CSS")]
    pub wol_master_hand_css: Option<bool>,

    #[serde(rename = "MARX_STAGE")]
    pub marx_stage: Option<bool>,
    #[serde(rename = "GANON_STAGE")]
    pub ganon_stage: Option<bool>,
    #[serde(rename = "DRACULA_STAGE")]
    pub dracula_stage: Option<bool>,
    #[serde(rename = "GALLEOM_STAGE")]
    pub galleom_stage: Option<bool>,
    #[serde(rename = "RATHALOS_STAGE")]
    pub rathalos_stage: Option<bool>,
    #[serde(rename = "FINAL2_STAGE")]
    pub final2_stage: Option<bool>,
    #[serde(rename = "FINAL3_STAGE")]
    pub final3_stage: Option<bool>,

    #[serde(rename = "MASTER_HAND_HP")]
    pub master_hand_hp: Option<f32>,
    #[serde(rename = "CRAZY_HAND_HP")]
    pub crazy_hand_hp: Option<f32>,
    #[serde(rename = "DHARKON_HP")]
    pub dharkon_hp: Option<f32>,
    #[serde(rename = "GALEEM_HP")]
    pub galeem_hp: Option<f32>,
    #[serde(rename = "MARX_HP")]
    pub marx_hp: Option<f32>,
    #[serde(rename = "GIGA_BOWSER_HP")]
    pub giga_bowser_hp: Option<f32>,
    #[serde(rename = "GANON_HP")]
    pub ganon_hp: Option<f32>,
    #[serde(rename = "DRACULA_PHASE_1_HP")]
    pub dracula_phase_1_hp: Option<f32>,
    #[serde(rename = "DRACULA_PHASE_2_HP")]
    pub dracula_phase_2_hp: Option<f32>,
    #[serde(rename = "RATHALOS_HP")]
    pub rathalos_hp: Option<f32>,
    #[serde(rename = "GALLEOM_HP")]
    pub galleom_hp: Option<f32>,
    #[serde(rename = "WOL_MASTER_HAND_HP")]
    pub wol_master_hand_hp: Option<f32>,
    #[serde(rename = "DHARKON_RAGE_HP")]
    pub dharkon_rage_hp: Option<f32>,
    #[serde(rename = "GALEEM_RAGE_HP")]
    pub galeem_rage_hp: Option<f32>,
    #[serde(rename = "GALLEOM_RAGE_HP")]
    pub galleom_rage_hp: Option<f32>,
}

// The KO logic and the HUD must use the same health pool, including when
// a user upgrades without adding new fields to their existing config.
macro_rules! hp_defaults {
    ($($field:ident: $value:literal),+ $(,)?) => {
        $(pub fn $field(&self) -> f32 { self.$field.unwrap_or($value) })+
    };
}

impl Options {
    hp_defaults! {
        master_hand_hp: 400.0, crazy_hand_hp: 400.0, wol_master_hand_hp: 400.0,
        dharkon_hp: 400.0, galeem_hp: 400.0, marx_hp: 400.0, giga_bowser_hp: 600.0,
        ganon_hp: 600.0, dracula_phase_1_hp: 160.0, dracula_phase_2_hp: 500.0,
        rathalos_hp: 600.0, galleom_hp: 700.0,
    }
    #[inline]
    pub fn condense_bosses_into_single_slot(&self) -> bool {
        self.condense_bosses_into_single_slot.unwrap_or(false)
    }
}

#[derive(Deserialize, Debug)]
pub struct Config {
    pub options: Options,
}

fn find_config_path() -> Option<String> {
    let default_path = "sd:/ultimate/mods/Bosses/config.toml";
    if fs::metadata(default_path).is_ok() {
        return Some(default_path.to_string());
    }
    let mods_root = "sd:/ultimate/mods";
    let mut preferred = Vec::new();
    let mut others = Vec::new();
    if let Ok(entries) = fs::read_dir(mods_root) {
        for entry in entries.flatten() {
            if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                let dir_name = entry.file_name().to_string_lossy().to_lowercase();
                let candidate = format!("{}/config.toml", entry.path().to_string_lossy());

                if fs::metadata(&candidate).is_ok() {
                    if dir_name.contains("boss") || dir_name.contains("comp_boss") {
                        preferred.push(candidate);
                    } else {
                        others.push(candidate);
                    }
                }
            }
        }
    }
    let try_parse = |p: &str| -> Option<String> {
        if let Ok(contents) = fs::read_to_string(p) {
            if toml::from_str::<Config>(&contents).is_ok() {
                return Some(p.to_string());
            }
        }
        None
    };
    for p in preferred.iter().chain(others.iter()) {
        if let Some(ok) = try_parse(p) {
            return Some(ok);
        }
    }
    let fallbacks = [
        "sd:/ultimate/comp_boss/config.toml",
        "sd:/config/comp_boss/config.toml",
        "sd:/comp_boss/config.toml",
    ];
    for p in &fallbacks {
        if let Some(ok) = try_parse(p) {
            return Some(ok);
        }
    }
    None
}

pub fn load_config() -> Config {
    let searched_hint = "\
- sd:/ultimate/mods/Bosses/config.toml
- sd:/ultimate/mods/*/config.toml   (boss-like folder names preferred)
- sd:/ultimate/comp_boss/config.toml
- sd:/config/comp_boss/config.toml
";
    // `show_error` needs its texts to end in `\0`.
    let path = match find_config_path() {
        Some(p) => p,
        None => {
            show_error(
                0x01,
                "Missing config.toml for Competitive Playable Bosses\0",
                &format!(
                    "I couldn’t find a config.toml for this mod.\nSearched:\n{}\n\
                     Put your config.toml inside your mod’s folder (any name), or one of the fallback locations above.\0",
                    searched_hint
                ),
            );
            exit(0);
        }
    };
    match fs::read_to_string(&path) {
        Ok(contents) => toml::from_str(&contents).unwrap_or_else(|e| {
            show_error(
                0x02,
                "Failed to parse config.toml\0",
                &format!("TOML parse error: {}\nCheck formatting at:\n{}\0", e, path),
            );
            exit(0);
        }),
        Err(e) => {
            show_error(
                0x01,
                "Unreadable config.toml for Competitive Playable Bosses\0",
                &format!("Error: {}\nTried to read:\n{}\0", e, path),
            );
            exit(0);
        }
    }
}

pub static CONFIG: Lazy<Config> = Lazy::new(load_config);

/// `BOSS_RESPAWN`, or a Time match: nobody runs out of lives there, so a boss that stays out
/// leaves its player with nothing to do until the clock runs out (GitHub issue 101).
pub fn bosses_come_back() -> bool {
    CONFIG.options.boss_respawn.unwrap_or(false) || crate::boss_helpers::time_match()
}

/// `bosses_come_back` for the bosses' own death and respawn code. Training ignores it: every boss
/// comes back there anyway, as with the option off. With it on, Training revived a CPU boss's
/// host early and its new boss died at once, over and over (13.0.5, Dec 17).
pub fn boss_respawn() -> bool {
    bosses_come_back() && !unsafe { smash::app::smashball::is_training_mode() }
}

/// Directory the active `config.toml` was loaded from, resolved once. Sibling
/// plugin state (such as the persisted boss selection) lives beside it so it
/// follows whichever mod folder the user actually installed.
pub static CONFIG_DIR: Lazy<Option<String>> = Lazy::new(|| {
    let path = find_config_path()?;
    let cut = path.rfind('/')?;
    Some(path[..cut].to_string())
});

#[cfg(test)]
mod tests {
    #[test]
    fn custom_and_omitted_hp_fields_share_gameplay_defaults() {
        let cfg: super::Config = toml::from_str("[options]\nGALLEOM_HP = 845.5\nDRACULA_PHASE_2_HP = 333.0\nBOSS_HP_HUD = false").unwrap();
        assert_eq!(cfg.options.galleom_hp(), 845.5);
        assert_eq!(cfg.options.dracula_phase_1_hp(), 160.0);
        assert_eq!(cfg.options.dracula_phase_2_hp(), 333.0);
        assert_eq!(cfg.options.boss_hp_hud, Some(false));
        let shipped: super::Config = toml::from_str(include_str!("../Bosses/config.toml")).unwrap();
        assert_eq!(shipped.options.boss_hp_hud, Some(true));
        assert_eq!(shipped.options.boss_hp_bar, Some(true));
        assert_eq!(shipped.options.boss_stacking, Some(true));
        assert_eq!(shipped.options.cinematic_boss_entry, Some(true));
    }

    use super::*;

    #[test]
    fn condensed_mode_defaults_off_when_omitted() {
        let config: Config = toml::from_str("[options]\n").expect("minimal config should parse");
        assert!(!config.options.condense_bosses_into_single_slot());
    }

    #[test]
    fn condensed_mode_parses_both_explicit_values() {
        let enabled: Config =
            toml::from_str("[options]\nCONDENSE_BOSSES_INTO_SINGLE_SLOT = true\n")
                .expect("enabled condensed config should parse");
        let disabled: Config =
            toml::from_str("[options]\nCONDENSE_BOSSES_INTO_SINGLE_SLOT = false\n")
                .expect("disabled condensed config should parse");

        assert!(enabled.options.condense_bosses_into_single_slot());
        assert!(!disabled.options.condense_bosses_into_single_slot());
    }

    #[test]
    fn distributed_config_keeps_condensed_mode_disabled_by_default() {
        let distributed = include_str!("../Bosses/config.toml");
        let config: Config = toml::from_str(distributed).expect("distributed config should parse");
        assert!(!config.options.condense_bosses_into_single_slot());
    }

    #[test]
    fn distributed_config_declares_every_css_option() {
        let distributed = include_str!("../Bosses/config.toml");
        let config: Config = toml::from_str(distributed).expect("distributed config should parse");
        let options = &config.options;
        assert_eq!(
            [
                options.master_hand_css,
                options.crazy_hand_css,
                options.dharkon_css,
                options.galeem_css,
                options.marx_css,
                options.giga_bowser_css,
                options.ganon_css,
                options.dracula_css,
                options.rathalos_css,
                options.galleom_css,
                options.wol_master_hand_css,
            ],
            [Some(true); 11]
        );
    }
}
