use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Id,
}

impl Lang {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match strip_quotes(raw).to_ascii_lowercase().as_str() {
            "en" | "english" => Some(Self::En),
            "id" | "indonesian" => Some(Self::Id),
            _ => None,
        }
    }
}

pub const fn tr<'a>(lang: Lang, en: &'a str, id: &'a str) -> &'a str {
    match lang {
        Lang::En => en,
        Lang::Id => id,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPreset {
    Levelup,
    Challenge,
    Chime,
    Orb,
    None,
}

impl SoundPreset {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Levelup => "levelup",
            Self::Challenge => "challenge",
            Self::Chime => "chime",
            Self::Orb => "orb",
            Self::None => "none",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match strip_quotes(raw).to_ascii_lowercase().as_str() {
            "levelup" | "level_up" => Some(Self::Levelup),
            "challenge" | "toast" => Some(Self::Challenge),
            "chime" | "amethyst" => Some(Self::Chime),
            "orb" | "xp" => Some(Self::Orb),
            "none" | "off" | "false" => Some(Self::None),
            _ => None,
        }
    }
}

fn strip_quotes(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return &line[..idx],
            _ => {}
        }
    }
    line
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestOverride {
    pub target: Option<u32>,
    pub skill_xp: Option<u64>,
    pub skill_points: Option<u32>,
    pub reward_item: Option<String>,
    pub reward_count: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct PluginConfig {
    pub config_version: u32,
    pub lang: Lang,
    pub skillstree_integration: bool,
    pub anti_exploit_placed_blocks: bool,
    pub disable_in_creative: bool,

    pub daily_xp_multiplier_percent: u32,
    pub weekly_xp_multiplier_percent: u32,
    pub daily_target_percent: u32,
    pub weekly_target_percent: u32,
    pub daily_bonus_points: u32,
    pub weekly_bonus_points: u32,
    pub daily_item_multiplier: u8,
    pub weekly_item_multiplier: u8,

    pub quest_complete_chat: bool,
    pub quest_complete_overlay: bool,
    pub quest_complete_title: bool,
    pub quest_complete_sound: SoundPreset,
    pub quest_claim_sound: SoundPreset,
    pub quest_claim_particles: bool,
    pub join_ready_reminder: bool,

    pub overrides: BTreeMap<String, QuestOverride>,
}

impl Default for PluginConfig {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            lang: Lang::En,
            skillstree_integration: true,
            anti_exploit_placed_blocks: true,
            disable_in_creative: true,

            daily_xp_multiplier_percent: 100,
            weekly_xp_multiplier_percent: 100,
            daily_target_percent: 100,
            weekly_target_percent: 100,
            daily_bonus_points: 0,
            weekly_bonus_points: 0,
            daily_item_multiplier: 1,
            weekly_item_multiplier: 1,

            quest_complete_chat: true,
            quest_complete_overlay: true,
            quest_complete_title: true,
            quest_complete_sound: SoundPreset::Chime,
            quest_claim_sound: SoundPreset::Levelup,
            quest_claim_particles: true,
            join_ready_reminder: true,

            overrides: BTreeMap::new(),
        }
    }
}

impl PluginConfig {
    pub fn effective_target(&self, id: &str, base_target: u32, is_daily: bool) -> u32 {
        if let Some(ov) = self.overrides.get(id).and_then(|o| o.target) {
            return ov.max(1);
        }
        let pct = if is_daily {
            self.daily_target_percent
        } else {
            self.weekly_target_percent
        };
        let scaled = u64::from(base_target).saturating_mul(u64::from(pct)).div_ceil(100);
        scaled.clamp(1, 100_000) as u32
    }

    pub fn effective_skill_xp(&self, id: &str, base_xp: u64, is_daily: bool) -> u64 {
        let xp = self
            .overrides
            .get(id)
            .and_then(|o| o.skill_xp)
            .unwrap_or(base_xp);
        let pct = if is_daily {
            self.daily_xp_multiplier_percent
        } else {
            self.weekly_xp_multiplier_percent
        };
        xp.saturating_mul(u64::from(pct)).div_ceil(100)
    }

    pub fn effective_skill_points(&self, id: &str, base_pts: u32, is_daily: bool) -> u32 {
        let pts = self
            .overrides
            .get(id)
            .and_then(|o| o.skill_points)
            .unwrap_or(base_pts);
        let bonus = if is_daily {
            self.daily_bonus_points
        } else {
            self.weekly_bonus_points
        };
        pts.saturating_add(bonus).min(50)
    }

    pub fn effective_reward_item<'a>(
        &'a self,
        id: &str,
        base_item: &'a str,
        base_count: u8,
        is_daily: bool,
    ) -> (&'a str, u8) {
        if let Some(ov) = self.overrides.get(id) {
            let item = ov.reward_item.as_deref().unwrap_or(base_item);
            let count = ov.reward_count.unwrap_or(base_count).min(64);
            return (item, count);
        }
        let mult = if is_daily {
            self.daily_item_multiplier
        } else {
            self.weekly_item_multiplier
        };
        if mult == 0 {
            return (base_item, 0);
        }
        (base_item, base_count.saturating_mul(mult).min(64))
    }

    pub fn to_toml(&self) -> String {
        let mut out = format!(
            "# NXQuests configuration by JustSEMI (requires NXCore)\n\
             # Run /quest admin reload after editing this file.\n\
             config_version = {}\n\
             \n\
             [general]\n\
             # Language: \"en\" (English, default) or \"id\" (Indonesian)\n\
             lang = \"{}\"\n\
             # Grant NXSkills XP & skill points via console commands when claiming quests\n\
             nxskills_integration = {}\n\
             # Ignore player-placed blocks so players cannot farm quest progress\n\
             anti_exploit_placed_blocks = {}\n\
             # Skip quest progress while in Creative mode\n\
             disable_in_creative = {}\n\
             \n\
             [rewards]\n\
             # Percentage multipliers for SkillsTree XP rewards (10-1000). 100 = 1.0x.\n\
             daily_xp_multiplier_percent = {}\n\
             weekly_xp_multiplier_percent = {}\n\
             # Percentage scaling for quest targets (25-500). 50 = half as hard, 200 = twice as hard.\n\
             daily_target_percent = {}\n\
             weekly_target_percent = {}\n\
             # Extra SkillsTree skill points added to every quest (0-10)\n\
             daily_bonus_points = {}\n\
             weekly_bonus_points = {}\n\
             # Vanilla item reward multiplier (0 disables item rewards, max 4, capped at 64 items)\n\
             daily_item_multiplier = {}\n\
             weekly_item_multiplier = {}\n\
             \n\
             [notifications]\n\
             quest_complete_chat = {}\n\
             quest_complete_overlay = {}\n\
             quest_complete_title = {}\n\
             # Sound presets: \"chime\", \"levelup\", \"challenge\", \"orb\", \"none\"\n\
             quest_complete_sound = \"{}\"\n\
             quest_claim_sound = \"{}\"\n\
             quest_claim_particles = {}\n\
             join_ready_reminder = {}\n\
             \n\
             [quest_overrides]\n\
             # Optional per-quest overrides. Uncomment and edit any entry to customize.\n\
             # Formats: target.<id> = N | xp.<id> = N | pts.<id> = N | reward.<id> = \"item_id:count\"\n\
             # Daily IDs:  d_mine_stone, d_mine_ore, d_dig_earth, d_chop_log, d_harvest_crop, d_catch_fish,\n\
             #             d_kill_mob, d_eat_food, d_gain_xp, d_mine_deep, d_timber_run, d_angler_day\n\
             # Weekly IDs: w_mine_stone, w_mine_ore, w_dig_earth, w_chop_log, w_harvest_crop, w_catch_fish,\n\
             #             w_kill_mob, w_eat_food, w_gain_xp, w_harvest_feast\n\
             # Example:\n\
             # target.d_mine_ore = 10\n\
             # xp.d_mine_ore = 250\n\
             # pts.d_mine_ore = 2\n\
             # reward.d_mine_ore = \"iron_ingot:8\"\n",
            CONFIG_VERSION,
            self.lang.as_str(),
            self.skillstree_integration,
            self.anti_exploit_placed_blocks,
            self.disable_in_creative,
            self.daily_xp_multiplier_percent,
            self.weekly_xp_multiplier_percent,
            self.daily_target_percent,
            self.weekly_target_percent,
            self.daily_bonus_points,
            self.weekly_bonus_points,
            self.daily_item_multiplier,
            self.weekly_item_multiplier,
            self.quest_complete_chat,
            self.quest_complete_overlay,
            self.quest_complete_title,
            self.quest_complete_sound.as_str(),
            self.quest_claim_sound.as_str(),
            self.quest_claim_particles,
            self.join_ready_reminder,
        );

        for (id, ov) in &self.overrides {
            if let Some(t) = ov.target {
                out.push_str(&format!("target.{id} = {t}\n"));
            }
            if let Some(x) = ov.skill_xp {
                out.push_str(&format!("xp.{id} = {x}\n"));
            }
            if let Some(p) = ov.skill_points {
                out.push_str(&format!("pts.{id} = {p}\n"));
            }
            if let Some(item) = &ov.reward_item {
                let cnt = ov.reward_count.unwrap_or(1);
                out.push_str(&format!("reward.{id} = \"{item}:{cnt}\"\n"));
            } else if let Some(cnt) = ov.reward_count {
                out.push_str(&format!("reward.{id} = \":{cnt}\"\n"));
            }
        }
        out
    }

    pub fn parse_into(&mut self, text: &str) {
        self.config_version = 1;
        for raw_line in text.lines() {
            let line = strip_inline_comment(raw_line).trim();
            if line.is_empty() || (line.starts_with('[') && line.ends_with(']')) {
                continue;
            }
            let Some((key, raw_val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = raw_val.trim();

            if let Some(id) = key.strip_prefix("target.").map(str::trim)
                && !id.is_empty()
                && let Ok(v) = val.parse::<u32>()
            {
                self.overrides.entry(id.to_string()).or_default().target = Some(v.clamp(1, 100_000));
                continue;
            }
            if let Some(id) = key.strip_prefix("xp.").map(str::trim)
                && !id.is_empty()
                && let Ok(v) = val.parse::<u64>()
            {
                self.overrides.entry(id.to_string()).or_default().skill_xp = Some(v.min(50_000));
                continue;
            }
            if let Some(id) = key.strip_prefix("pts.").map(str::trim)
                && !id.is_empty()
                && let Ok(v) = val.parse::<u32>()
            {
                self.overrides.entry(id.to_string()).or_default().skill_points = Some(v.min(50));
                continue;
            }
            if let Some(id) = key.strip_prefix("reward.").map(str::trim)
                && !id.is_empty()
            {
                let spec = strip_quotes(val);
                let (item_part, cnt_part) = spec.split_once(':').unwrap_or((spec.as_str(), "1"));
                let ov = self.overrides.entry(id.to_string()).or_default();
                let item_clean = item_part.trim().strip_prefix("minecraft:").unwrap_or(item_part.trim());
                if !item_clean.is_empty() {
                    ov.reward_item = Some(item_clean.to_string());
                }
                if let Ok(cnt) = cnt_part.trim().parse::<u8>() {
                    ov.reward_count = Some(cnt.min(64));
                }
                continue;
            }

            match key {
                "config_version" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.config_version = v;
                    }
                }
                "lang" => {
                    if let Some(lang) = Lang::parse(val) {
                        self.lang = lang;
                    }
                }
                "nxskills_integration" | "skillstree_integration" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.skillstree_integration = v;
                    }
                }
                "anti_exploit_placed_blocks" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.anti_exploit_placed_blocks = v;
                    }
                }
                "disable_in_creative" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.disable_in_creative = v;
                    }
                }
                "daily_xp_multiplier_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.daily_xp_multiplier_percent = v.clamp(10, 1000);
                    }
                }
                "weekly_xp_multiplier_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.weekly_xp_multiplier_percent = v.clamp(10, 1000);
                    }
                }
                "daily_target_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.daily_target_percent = v.clamp(25, 500);
                    }
                }
                "weekly_target_percent" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.weekly_target_percent = v.clamp(25, 500);
                    }
                }
                "daily_bonus_points" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.daily_bonus_points = v.min(10);
                    }
                }
                "weekly_bonus_points" => {
                    if let Ok(v) = val.parse::<u32>() {
                        self.weekly_bonus_points = v.min(10);
                    }
                }
                "daily_item_multiplier" => {
                    if let Ok(v) = val.parse::<u8>() {
                        self.daily_item_multiplier = v.min(4);
                    }
                }
                "weekly_item_multiplier" => {
                    if let Ok(v) = val.parse::<u8>() {
                        self.weekly_item_multiplier = v.min(4);
                    }
                }
                "quest_complete_chat" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.quest_complete_chat = v;
                    }
                }
                "quest_complete_overlay" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.quest_complete_overlay = v;
                    }
                }
                "quest_complete_title" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.quest_complete_title = v;
                    }
                }
                "quest_complete_sound" => {
                    if let Some(s) = SoundPreset::parse(val) {
                        self.quest_complete_sound = s;
                    }
                }
                "quest_claim_sound" => {
                    if let Some(s) = SoundPreset::parse(val) {
                        self.quest_claim_sound = s;
                    }
                }
                "quest_claim_particles" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.quest_claim_particles = v;
                    }
                }
                "join_ready_reminder" => {
                    if let Ok(v) = val.parse::<bool>() {
                        self.join_ready_reminder = v;
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.toml")
}

pub fn load_or_create_config(data_dir: &Path) -> Result<PluginConfig, String> {
    if !data_dir.as_os_str().is_empty()
        && !data_dir.exists()
        && let Err(err) = fs::create_dir_all(data_dir)
    {
        return Err(format!("failed to create data folder: {err}"));
    }
    let path = config_path(data_dir);
    let mut cfg = PluginConfig::default();
    if path.exists() {
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read config.toml: {err}"))?;
        cfg.parse_into(&content);
        if cfg.config_version < CONFIG_VERSION {
            let backup = data_dir.join("config.toml.bak");
            let _ = fs::write(&backup, &content);
            cfg.config_version = CONFIG_VERSION;
            fs::write(&path, cfg.to_toml())
                .map_err(|err| format!("failed to upgrade config.toml: {err}"))?;
        }
    } else {
        fs::write(&path, cfg.to_toml())
            .map_err(|err| format!("failed to write config.toml: {err}"))?;
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_and_overrides_work() {
        let mut cfg = PluginConfig::default();
        assert_eq!(cfg.lang, Lang::En);
        assert!(cfg.skillstree_integration);
        cfg.parse_into(
            "lang = \"id\"\n\
             skillstree_integration = false\n\
             daily_xp_multiplier_percent = 5000\n\
             weekly_xp_multiplier_percent = 5\n\
             daily_target_percent = 50\n\
             daily_bonus_points = 2\n\
             daily_item_multiplier = 2\n\
             quest_complete_sound = \"challenge\"\n\
             target.d_mine_ore = 8\n\
             xp.d_mine_ore = 300\n\
             pts.d_mine_ore = 3\n\
             reward.d_mine_ore = \"diamond:2\"\n",
        );
        assert_eq!(cfg.config_version, 1);
        assert_eq!(cfg.lang, Lang::Id);
        assert!(!cfg.skillstree_integration);
        assert_eq!(cfg.daily_xp_multiplier_percent, 1000);
        assert_eq!(cfg.weekly_xp_multiplier_percent, 10);
        assert_eq!(cfg.effective_target("d_mine_ore", 14, true), 8);
        assert_eq!(cfg.effective_target("d_mine_stone", 48, true), 24);
        assert_eq!(cfg.effective_skill_xp("d_mine_ore", 160, true), 3000);
        assert_eq!(cfg.effective_skill_points("d_mine_ore", 1, true), 5);
        assert_eq!(cfg.effective_reward_item("d_mine_ore", "iron_ingot", 4, true), ("diamond", 2));
        assert_eq!(cfg.effective_reward_item("d_mine_stone", "coal", 16, true), ("coal", 32));
        assert_eq!(cfg.quest_complete_sound, SoundPreset::Challenge);

        let mut reparsed = PluginConfig::default();
        reparsed.parse_into(&cfg.to_toml());
        assert_eq!(reparsed.config_version, CONFIG_VERSION);
        assert_eq!(reparsed.lang, Lang::Id);
        assert_eq!(reparsed.effective_target("d_mine_ore", 14, true), 8);
        assert_eq!(reparsed.effective_reward_item("d_mine_ore", "iron_ingot", 4, true), ("diamond", 2));
    }
}
