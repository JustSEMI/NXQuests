pub const QUESTS_PER_PERIOD: usize = 5;
pub const SECS_PER_DAY: u64 = 86_400;
pub const SECS_PER_WEEK: u64 = 604_800;
// Unix epoch (1970-01-01) was Thursday; shifting +3 days aligns week rollover to Monday 00:00 UTC.
const WEEK_EPOCH_SHIFT_SECS: u64 = 259_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Daily,
    Weekly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestObjective {
    MineStone,
    MineOre,
    DigEarth,
    ChopLog,
    HarvestCrop,
    CatchFish,
    KillMob,
    EatFood,
    GainVanillaXp,
}

#[derive(Debug, Clone, Copy)]
pub struct QuestTemplate {
    pub id: &'static str,
    pub period: Period,
    pub objective: QuestObjective,
    pub target: u32,
    pub icon: &'static str,
    pub branch_en: &'static str,
    pub skill_xp: u64,
    pub skill_points: u32,
    pub reward_item: &'static str,
    pub reward_count: u8,
    pub title_en: &'static str,
    pub title_id: &'static str,
    pub desc_en: &'static str,
    pub desc_id: &'static str,
}

pub const DAILY_POOL: [QuestTemplate; 12] = [
    QuestTemplate {
        id: "d_mine_stone",
        period: Period::Daily,
        objective: QuestObjective::MineStone,
        target: 48,
        icon: "iron_pickaxe",
        branch_en: "mining",
        skill_xp: 120,
        skill_points: 0,
        reward_item: "coal",
        reward_count: 16,
        title_en: "Stone Shift",
        title_id: "Gali Batu",
        desc_en: "Break 48 natural stone blocks",
        desc_id: "Pecahkan 48 blok batu alami",
    },
    QuestTemplate {
        id: "d_mine_ore",
        period: Period::Daily,
        objective: QuestObjective::MineOre,
        target: 14,
        icon: "raw_iron",
        branch_en: "mining",
        skill_xp: 160,
        skill_points: 1,
        reward_item: "iron_ingot",
        reward_count: 4,
        title_en: "Ore Run",
        title_id: "Buruan Ore",
        desc_en: "Mine 14 natural ore blocks",
        desc_id: "Tambang 14 blok ore alami",
    },
    QuestTemplate {
        id: "d_dig_earth",
        period: Period::Daily,
        objective: QuestObjective::DigEarth,
        target: 48,
        icon: "iron_shovel",
        branch_en: "digger",
        skill_xp: 110,
        skill_points: 0,
        reward_item: "clay_ball",
        reward_count: 8,
        title_en: "Excavation",
        title_id: "Gali Tanah",
        desc_en: "Dig 48 dirt, sand, gravel, or clay",
        desc_id: "Gali 48 tanah, pasir, gravel, atau liat",
    },
    QuestTemplate {
        id: "d_chop_log",
        period: Period::Daily,
        objective: QuestObjective::ChopLog,
        target: 32,
        icon: "iron_axe",
        branch_en: "woodcutting",
        skill_xp: 130,
        skill_points: 0,
        reward_item: "oak_planks",
        reward_count: 16,
        title_en: "Timber Task",
        title_id: "Tebang Kayu",
        desc_en: "Chop 32 natural logs",
        desc_id: "Tebang 32 batang kayu alami",
    },
    QuestTemplate {
        id: "d_harvest_crop",
        period: Period::Daily,
        objective: QuestObjective::HarvestCrop,
        target: 24,
        icon: "wheat",
        branch_en: "farming",
        skill_xp: 130,
        skill_points: 0,
        reward_item: "bread",
        reward_count: 8,
        title_en: "Field Harvest",
        title_id: "Panen Ladang",
        desc_en: "Harvest 24 mature crops or berries",
        desc_id: "Panen 24 tanaman matang atau beri",
    },
    QuestTemplate {
        id: "d_catch_fish",
        period: Period::Daily,
        objective: QuestObjective::CatchFish,
        target: 6,
        icon: "fishing_rod",
        branch_en: "fishing",
        skill_xp: 150,
        skill_points: 1,
        reward_item: "cooked_salmon",
        reward_count: 4,
        title_en: "Morning Catch",
        title_id: "Pancing Harian",
        desc_en: "Catch 6 fish while fishing",
        desc_id: "Tangkap 6 ikan saat memancing",
    },
    QuestTemplate {
        id: "d_kill_mob",
        period: Period::Daily,
        objective: QuestObjective::KillMob,
        target: 12,
        icon: "iron_sword",
        branch_en: "combat",
        skill_xp: 160,
        skill_points: 1,
        reward_item: "cooked_beef",
        reward_count: 4,
        title_en: "Night Patrol",
        title_id: "Patroli Malam",
        desc_en: "Defeat 12 mobs in combat",
        desc_id: "Kalahkan 12 mob dalam pertarungan",
    },
    QuestTemplate {
        id: "d_eat_food",
        period: Period::Daily,
        objective: QuestObjective::EatFood,
        target: 8,
        icon: "cooked_beef",
        branch_en: "survival",
        skill_xp: 90,
        skill_points: 0,
        reward_item: "golden_carrot",
        reward_count: 2,
        title_en: "Stay Fed",
        title_id: "Bekal Survival",
        desc_en: "Eat 8 food items",
        desc_id: "Makan 8 item makanan",
    },
    QuestTemplate {
        id: "d_gain_xp",
        period: Period::Daily,
        objective: QuestObjective::GainVanillaXp,
        target: 60,
        icon: "experience_bottle",
        branch_en: "survival",
        skill_xp: 120,
        skill_points: 0,
        reward_item: "experience_bottle",
        reward_count: 2,
        title_en: "Orb Collector",
        title_id: "Kumpul Orb XP",
        desc_en: "Collect 60 vanilla XP",
        desc_id: "Kumpulkan 60 XP vanilla",
    },
    QuestTemplate {
        id: "d_mine_deep",
        period: Period::Daily,
        objective: QuestObjective::MineOre,
        target: 20,
        icon: "raw_gold",
        branch_en: "mining",
        skill_xp: 200,
        skill_points: 1,
        reward_item: "gold_ingot",
        reward_count: 2,
        title_en: "Deep Vein",
        title_id: "Urat Dalam",
        desc_en: "Mine 20 natural ore blocks",
        desc_id: "Tambang 20 blok ore alami",
    },
    QuestTemplate {
        id: "d_timber_run",
        period: Period::Daily,
        objective: QuestObjective::ChopLog,
        target: 48,
        icon: "spruce_log",
        branch_en: "woodcutting",
        skill_xp: 170,
        skill_points: 1,
        reward_item: "golden_apple",
        reward_count: 1,
        title_en: "Lumber Run",
        title_id: "Borongan Kayu",
        desc_en: "Chop 48 natural logs",
        desc_id: "Tebang 48 batang kayu alami",
    },
    QuestTemplate {
        id: "d_angler_day",
        period: Period::Daily,
        objective: QuestObjective::CatchFish,
        target: 10,
        icon: "cod",
        branch_en: "fishing",
        skill_xp: 190,
        skill_points: 1,
        reward_item: "emerald",
        reward_count: 1,
        title_en: "Quiet Pier",
        title_id: "Dermaga Tenang",
        desc_en: "Catch 10 fish while fishing",
        desc_id: "Tangkap 10 ikan saat memancing",
    },
];

pub const WEEKLY_POOL: [QuestTemplate; 10] = [
    QuestTemplate {
        id: "w_mine_stone",
        period: Period::Weekly,
        objective: QuestObjective::MineStone,
        target: 320,
        icon: "diamond_pickaxe",
        branch_en: "mining",
        skill_xp: 650,
        skill_points: 3,
        reward_item: "diamond",
        reward_count: 2,
        title_en: "Tunnel Master",
        title_id: "Juru Terowongan",
        desc_en: "Break 320 natural stone blocks",
        desc_id: "Pecahkan 320 blok batu alami",
    },
    QuestTemplate {
        id: "w_mine_ore",
        period: Period::Weekly,
        objective: QuestObjective::MineOre,
        target: 90,
        icon: "gold_ingot",
        branch_en: "mining",
        skill_xp: 850,
        skill_points: 5,
        reward_item: "iron_ingot",
        reward_count: 12,
        title_en: "Ore Baron",
        title_id: "Pencari Tambang",
        desc_en: "Mine 90 natural ore blocks",
        desc_id: "Tambang 90 blok ore alami",
    },
    QuestTemplate {
        id: "w_dig_earth",
        period: Period::Weekly,
        objective: QuestObjective::DigEarth,
        target: 300,
        icon: "diamond_shovel",
        branch_en: "digger",
        skill_xp: 600,
        skill_points: 3,
        reward_item: "emerald",
        reward_count: 4,
        title_en: "Land Shaper",
        title_id: "Penggali Besar",
        desc_en: "Dig 300 dirt, sand, gravel, or clay",
        desc_id: "Gali 300 tanah, pasir, gravel, atau liat",
    },
    QuestTemplate {
        id: "w_chop_log",
        period: Period::Weekly,
        objective: QuestObjective::ChopLog,
        target: 220,
        icon: "diamond_axe",
        branch_en: "woodcutting",
        skill_xp: 700,
        skill_points: 3,
        reward_item: "golden_apple",
        reward_count: 3,
        title_en: "Forest Work",
        title_id: "Kerja Hutan",
        desc_en: "Chop 220 natural logs",
        desc_id: "Tebang 220 batang kayu alami",
    },
    QuestTemplate {
        id: "w_harvest_crop",
        period: Period::Weekly,
        objective: QuestObjective::HarvestCrop,
        target: 160,
        icon: "hay_block",
        branch_en: "farming",
        skill_xp: 700,
        skill_points: 4,
        reward_item: "golden_carrot",
        reward_count: 16,
        title_en: "Full Granary",
        title_id: "Panen Raya",
        desc_en: "Harvest 160 mature crops or berries",
        desc_id: "Panen 160 tanaman matang atau beri",
    },
    QuestTemplate {
        id: "w_catch_fish",
        period: Period::Weekly,
        objective: QuestObjective::CatchFish,
        target: 40,
        icon: "nautilus_shell",
        branch_en: "fishing",
        skill_xp: 800,
        skill_points: 4,
        reward_item: "nautilus_shell",
        reward_count: 1,
        title_en: "River Angler",
        title_id: "Nelayan Mingguan",
        desc_en: "Catch 40 fish while fishing",
        desc_id: "Tangkap 40 ikan saat memancing",
    },
    QuestTemplate {
        id: "w_kill_mob",
        period: Period::Weekly,
        objective: QuestObjective::KillMob,
        target: 75,
        icon: "diamond_sword",
        branch_en: "combat",
        skill_xp: 900,
        skill_points: 5,
        reward_item: "diamond",
        reward_count: 3,
        title_en: "Mob Hunter",
        title_id: "Pemburu Mob",
        desc_en: "Defeat 75 mobs in combat",
        desc_id: "Kalahkan 75 mob dalam pertarungan",
    },
    QuestTemplate {
        id: "w_eat_food",
        period: Period::Weekly,
        objective: QuestObjective::EatFood,
        target: 50,
        icon: "golden_carrot",
        branch_en: "survival",
        skill_xp: 550,
        skill_points: 2,
        reward_item: "golden_carrot",
        reward_count: 8,
        title_en: "Long Journey",
        title_id: "Perjalanan Panjang",
        desc_en: "Eat 50 food items",
        desc_id: "Makan 50 item makanan",
    },
    QuestTemplate {
        id: "w_gain_xp",
        period: Period::Weekly,
        objective: QuestObjective::GainVanillaXp,
        target: 400,
        icon: "emerald",
        branch_en: "survival",
        skill_xp: 750,
        skill_points: 4,
        reward_item: "experience_bottle",
        reward_count: 8,
        title_en: "XP Marathon",
        title_id: "Maraton XP",
        desc_en: "Collect 400 vanilla XP",
        desc_id: "Kumpulkan 400 XP vanilla",
    },
    QuestTemplate {
        id: "w_harvest_feast",
        period: Period::Weekly,
        objective: QuestObjective::HarvestCrop,
        target: 200,
        icon: "pumpkin",
        branch_en: "farming",
        skill_xp: 850,
        skill_points: 4,
        reward_item: "emerald",
        reward_count: 6,
        title_en: "Village Feast",
        title_id: "Pesta Panen",
        desc_en: "Harvest 200 mature crops or berries",
        desc_id: "Panen 200 tanaman matang atau beri",
    },
];

pub const fn day_id(now_secs: u64) -> u64 {
    now_secs / SECS_PER_DAY
}

pub const fn week_id(now_secs: u64) -> u64 {
    now_secs.saturating_add(WEEK_EPOCH_SHIFT_SECS) / SECS_PER_WEEK
}

pub const fn secs_until_next_day(now_secs: u64) -> u64 {
    SECS_PER_DAY - (now_secs % SECS_PER_DAY)
}

pub const fn secs_until_next_week(now_secs: u64) -> u64 {
    let shifted = now_secs.saturating_add(WEEK_EPOCH_SHIFT_SECS);
    SECS_PER_WEEK - (shifted % SECS_PER_WEEK)
}

pub fn format_duration(secs: u64) -> String {
    let days = secs / SECS_PER_DAY;
    let hours = (secs % SECS_PER_DAY) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

fn select_unique<'a>(pool: &'a [QuestTemplate], seed: u64) -> [&'a QuestTemplate; QUESTS_PER_PERIOD] {
    let mut picked = [0usize; QUESTS_PER_PERIOD];
    let mut picked_len = 0usize;
    let mut state = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xD1B5_4A32_D192_ED03);
    // First pass prefers distinct objectives for a balanced board.
    for _ in 0..48 {
        if picked_len == QUESTS_PER_PERIOD {
            break;
        }
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let idx = (state as usize) % pool.len();
        if picked[..picked_len].contains(&idx) {
            continue;
        }
        let obj = pool[idx].objective;
        if picked[..picked_len].iter().any(|&p| pool[p].objective == obj) {
            continue;
        }
        picked[picked_len] = idx;
        picked_len += 1;
    }
    // Fallback fill if the pool has fewer distinct objectives than QUESTS_PER_PERIOD.
    for i in 0..pool.len() {
        if picked_len == QUESTS_PER_PERIOD {
            break;
        }
        if !picked[..picked_len].contains(&i) {
            picked[picked_len] = i;
            picked_len += 1;
        }
    }
    [
        &pool[picked[0]],
        &pool[picked[1]],
        &pool[picked[2]],
        &pool[picked[3]],
        &pool[picked[4]],
    ]
}

pub fn daily_quests(day: u64) -> [&'static QuestTemplate; QUESTS_PER_PERIOD] {
    select_unique(&DAILY_POOL, day ^ 0xA5A5_1111)
}

pub fn weekly_quests(week: u64) -> [&'static QuestTemplate; QUESTS_PER_PERIOD] {
    select_unique(&WEEKLY_POOL, week ^ 0x5A5A_2222)
}

#[derive(Debug, Clone, Default)]
pub struct PlayerQuestState {
    pub day_id: u64,
    pub week_id: u64,
    pub daily_offset: u64,
    pub weekly_offset: u64,
    pub daily_prog: [u32; QUESTS_PER_PERIOD],
    pub daily_claimed: [bool; QUESTS_PER_PERIOD],
    pub weekly_prog: [u32; QUESTS_PER_PERIOD],
    pub weekly_claimed: [bool; QUESTS_PER_PERIOD],
    pub total_done: u32,
    pub total_sk_xp: u64,
    pub total_sk_pts: u32,
}

impl PlayerQuestState {
    pub fn sync_period(&mut self, now_secs: u64) -> bool {
        if now_secs == 0 {
            return false;
        }
        let cur_day = day_id(now_secs);
        let cur_week = week_id(now_secs);
        let mut changed = false;
        if cur_day > self.day_id {
            self.day_id = cur_day;
            self.daily_offset = 0;
            self.daily_prog = [0; QUESTS_PER_PERIOD];
            self.daily_claimed = [false; QUESTS_PER_PERIOD];
            changed = true;
        }
        if cur_week > self.week_id {
            self.week_id = cur_week;
            self.weekly_offset = 0;
            self.weekly_prog = [0; QUESTS_PER_PERIOD];
            self.weekly_claimed = [false; QUESTS_PER_PERIOD];
            changed = true;
        }
        changed
    }

    pub fn reroll(&mut self, now_secs: u64) {
        self.sync_period(now_secs);
        self.daily_offset = self.daily_offset.wrapping_add(1);
        self.weekly_offset = self.weekly_offset.wrapping_add(1);
        self.daily_prog = [0; QUESTS_PER_PERIOD];
        self.daily_claimed = [false; QUESTS_PER_PERIOD];
        self.weekly_prog = [0; QUESTS_PER_PERIOD];
        self.weekly_claimed = [false; QUESTS_PER_PERIOD];
    }

    pub fn active_daily(&self) -> [&'static QuestTemplate; QUESTS_PER_PERIOD] {
        daily_quests(self.day_id.wrapping_add(self.daily_offset.wrapping_mul(7919)))
    }

    pub fn active_weekly(&self) -> [&'static QuestTemplate; QUESTS_PER_PERIOD] {
        weekly_quests(self.week_id.wrapping_add(self.weekly_offset.wrapping_mul(104729)))
    }

    pub fn ready_count_with(&self, target_of: impl Fn(&QuestTemplate) -> u32) -> usize {
        let d = self.active_daily();
        let w = self.active_weekly();
        let d_ready = (0..QUESTS_PER_PERIOD)
            .filter(|&i| !self.daily_claimed[i] && self.daily_prog[i] >= target_of(d[i]))
            .count();
        let w_ready = (0..QUESTS_PER_PERIOD)
            .filter(|&i| !self.weekly_claimed[i] && self.weekly_prog[i] >= target_of(w[i]))
            .count();
        d_ready + w_ready
    }

    #[cfg(test)]
    pub fn ready_count(&self) -> usize {
        self.ready_count_with(|q| q.target)
    }

    pub fn done_counts(&self) -> (usize, usize) {
        (
            self.daily_claimed.iter().filter(|&&c| c).count(),
            self.weekly_claimed.iter().filter(|&&c| c).count(),
        )
    }

    /// Returns `(changed, newly_completed_templates)`.
    pub fn record_progress_with(
        &mut self,
        now_secs: u64,
        objective: QuestObjective,
        amount: u32,
        target_of: impl Fn(&QuestTemplate) -> u32,
    ) -> (bool, Vec<&'static QuestTemplate>) {
        let mut changed = self.sync_period(now_secs);
        let mut completed = Vec::new();
        if amount == 0 {
            return (changed, completed);
        }

        let daily = self.active_daily();
        for (i, q) in daily.iter().enumerate() {
            let target = target_of(q);
            if q.objective == objective && !self.daily_claimed[i] && self.daily_prog[i] < target {
                self.daily_prog[i] = self.daily_prog[i].saturating_add(amount).min(target);
                changed = true;
                if self.daily_prog[i] >= target {
                    completed.push(*q);
                }
            }
        }

        let weekly = self.active_weekly();
        for (i, q) in weekly.iter().enumerate() {
            let target = target_of(q);
            if q.objective == objective && !self.weekly_claimed[i] && self.weekly_prog[i] < target {
                self.weekly_prog[i] = self.weekly_prog[i].saturating_add(amount).min(target);
                changed = true;
                if self.weekly_prog[i] >= target {
                    completed.push(*q);
                }
            }
        }

        (changed, completed)
    }

    #[cfg(test)]
    pub fn record_progress(
        &mut self,
        now_secs: u64,
        objective: QuestObjective,
        amount: u32,
    ) -> (bool, Vec<&'static QuestTemplate>) {
        self.record_progress_with(now_secs, objective, amount, |q| q.target)
    }

    pub fn try_claim_with(
        &mut self,
        period: Period,
        idx: usize,
        target_of: impl Fn(&QuestTemplate) -> u32,
    ) -> Option<&'static QuestTemplate> {
        if idx >= QUESTS_PER_PERIOD {
            return None;
        }
        match period {
            Period::Daily => {
                let q = self.active_daily()[idx];
                if !self.daily_claimed[idx] && self.daily_prog[idx] >= target_of(q) {
                    self.daily_claimed[idx] = true;
                    self.total_done = self.total_done.saturating_add(1);
                    return Some(q);
                }
            }
            Period::Weekly => {
                let q = self.active_weekly()[idx];
                if !self.weekly_claimed[idx] && self.weekly_prog[idx] >= target_of(q) {
                    self.weekly_claimed[idx] = true;
                    self.total_done = self.total_done.saturating_add(1);
                    return Some(q);
                }
            }
        }
        None
    }

    #[cfg(test)]
    pub fn try_claim(&mut self, period: Period, idx: usize) -> Option<&'static QuestTemplate> {
        self.try_claim_with(period, idx, |q| q.target)
    }
}

pub fn pack_u32_arr(arr: &[u32; QUESTS_PER_PERIOD]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(QUESTS_PER_PERIOD * 6);
    for (i, v) in arr.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(&mut out, "{v}");
    }
    out
}

pub fn unpack_u32_arr(raw: &str) -> [u32; QUESTS_PER_PERIOD] {
    let mut out = [0u32; QUESTS_PER_PERIOD];
    for (i, part) in raw.split(',').take(QUESTS_PER_PERIOD).enumerate() {
        if let Ok(v) = part.trim().parse::<u32>() {
            out[i] = v;
        }
    }
    out
}

pub fn pack_bool_arr(arr: &[bool; QUESTS_PER_PERIOD]) -> String {
    let mut out = String::with_capacity(QUESTS_PER_PERIOD * 2);
    for (i, &v) in arr.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(if v { '1' } else { '0' });
    }
    out
}

pub fn unpack_bool_arr(raw: &str) -> [bool; QUESTS_PER_PERIOD] {
    let mut out = [false; QUESTS_PER_PERIOD];
    for (i, part) in raw.split(',').take(QUESTS_PER_PERIOD).enumerate() {
        out[i] = matches!(part.trim(), "1" | "true");
    }
    out
}

pub fn classify_block(block_key: &str) -> Option<(QuestObjective, bool)> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "ancient_debris" => Some((QuestObjective::MineOre, false)),
        n if n.ends_with("_ore") => Some((QuestObjective::MineOre, false)),
        "stone" | "deepslate" | "granite" | "diorite" | "andesite" | "tuff" | "calcite"
        | "netherrack" | "blackstone" | "basalt" | "end_stone" => {
            Some((QuestObjective::MineStone, false))
        }
        "clay" | "gravel" | "soul_sand" | "soul_soil" | "mud" | "packed_mud" | "dirt"
        | "grass_block" | "coarse_dirt" | "rooted_dirt" | "podzol" | "mycelium" | "sand"
        | "red_sand" | "snow" | "snow_block" | "powder_snow" => {
            Some((QuestObjective::DigEarth, false))
        }
        n if n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_stem")
            || n.ends_with("_hyphae") =>
        {
            Some((QuestObjective::ChopLog, false))
        }
        "wheat" | "carrots" | "potatoes" | "beetroots" | "nether_wart" | "sweet_berry_bush"
        | "melon" | "pumpkin" | "sugar_cane" | "cocoa" | "bamboo" | "cactus" | "kelp" => {
            Some((QuestObjective::HarvestCrop, true))
        }
        _ => None,
    }
}

fn required_crop_age(block_key: &str) -> Option<u32> {
    let name = block_key.strip_prefix("minecraft:").unwrap_or(block_key);
    match name {
        "wheat" | "carrots" | "potatoes" => Some(7),
        "beetroots" | "nether_wart" | "sweet_berry_bush" => Some(3),
        "cocoa" => Some(2),
        _ => None,
    }
}

pub fn is_crop_mature(block_key: &str, properties: &[(String, String)]) -> bool {
    let Some(required) = required_crop_age(block_key) else {
        return true;
    };
    let Some((_, value)) = properties.iter().find(|(k, _)| k == "age") else {
        return false;
    };
    value.parse::<u32>().is_ok_and(|age| age >= required)
}

pub fn is_edible_food_key(item_key: &str) -> bool {
    matches!(
        item_key,
        "apple"
            | "baked_potato"
            | "beef"
            | "beetroot"
            | "beetroot_soup"
            | "bread"
            | "carrot"
            | "chicken"
            | "chorus_fruit"
            | "cod"
            | "cooked_beef"
            | "cooked_chicken"
            | "cooked_cod"
            | "cooked_mutton"
            | "cooked_porkchop"
            | "cooked_rabbit"
            | "cooked_salmon"
            | "cookie"
            | "dried_kelp"
            | "enchanted_golden_apple"
            | "glow_berries"
            | "golden_apple"
            | "golden_carrot"
            | "honey_bottle"
            | "melon_slice"
            | "mushroom_stew"
            | "mutton"
            | "poisonous_potato"
            | "porkchop"
            | "potato"
            | "pufferfish"
            | "pumpkin_pie"
            | "rabbit"
            | "rabbit_stew"
            | "rotten_flesh"
            | "salmon"
            | "spider_eye"
            | "suspicious_stew"
            | "sweet_berries"
            | "tropical_fish"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn daily_and_weekly_selections_are_unique_and_balanced() {
        let daily = daily_quests(20_000);
        let weekly = weekly_quests(2_800);
        let d_ids: BTreeSet<&str> = daily.iter().map(|q| q.id).collect();
        let w_ids: BTreeSet<&str> = weekly.iter().map(|q| q.id).collect();
        assert_eq!(d_ids.len(), QUESTS_PER_PERIOD);
        assert_eq!(w_ids.len(), QUESTS_PER_PERIOD);
        let d_objs: BTreeSet<u8> = daily.iter().map(|q| q.objective as u8).collect();
        assert_eq!(d_objs.len(), QUESTS_PER_PERIOD);
    }

    #[test]
    fn progress_claim_rollover_and_packing_work() {
        let mut st = PlayerQuestState::default();
        let t0 = 1_766_500_000u64;
        st.sync_period(t0);
        let q0 = st.active_daily()[0];
        let (changed, done) = st.record_progress(t0, q0.objective, q0.target);
        assert!(changed);
        assert!(done.iter().any(|q| q.id == q0.id));
        assert!(st.ready_count() >= 1);

        let claimed = st.try_claim(Period::Daily, 0);
        assert!(claimed.is_some());
        assert!(st.try_claim(Period::Daily, 0).is_none());
        assert_eq!(st.total_done, 1);

        let packed_p = pack_u32_arr(&st.daily_prog);
        let packed_c = pack_bool_arr(&st.daily_claimed);
        assert_eq!(unpack_u32_arr(&packed_p), st.daily_prog);
        assert_eq!(unpack_bool_arr(&packed_c), st.daily_claimed);

        // Next day resets daily but keeps weekly untouched.
        assert!(st.sync_period(t0 + SECS_PER_DAY));
        assert_eq!(st.daily_prog, [0; QUESTS_PER_PERIOD]);
        assert_eq!(st.total_done, 1);
    }

    #[test]
    fn duration_and_crop_maturity_work() {
        assert_eq!(format_duration(3720), "1h 2m");
        assert_eq!(format_duration(90_000), "1d 1h");
        assert!(!is_crop_mature("minecraft:wheat", &[("age".into(), "4".into())]));
        assert!(!is_crop_mature("minecraft:wheat", &[]));
        assert!(is_crop_mature("minecraft:wheat", &[("age".into(), "7".into())]));
        assert!(is_edible_food_key("cooked_beef"));
        assert!(!is_edible_food_key("potion"));
        assert!(!is_edible_food_key("milk_bucket"));
        assert!(normalize_item_key_eq("Minecraft:Cooked_Beef", "cooked_beef"));
        assert!(!normalize_item_key_eq("minecraft:bread", "cooked_beef"));
    }

    #[test]
    fn clock_rollback_does_not_reset_progress() {
        let mut st = PlayerQuestState::default();
        let t0 = 1_766_500_000u64;
        assert!(st.sync_period(t0));
        let q0 = st.active_daily()[0];
        let _ = st.record_progress(t0, q0.objective, 1);
        assert!(!st.sync_period(0));
        assert!(!st.sync_period(t0 - SECS_PER_DAY * 3));
        assert_eq!(st.daily_prog[0], 1);
    }

    #[test]
    fn consume_verification_blocks_spam_and_tracks_back_to_back_eats() {
        assert_eq!(
            normalize_item_key("Minecraft:Enchanted_Golden_Apple"),
            "enchanted_golden_apple"
        );
        let mut active: Option<PendingConsume> = None;
        let mut awards = 0u32;

        // Spam right-click with count stuck at 5 awards nothing and expires.
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 5, 1),
            ConsumeEventOutcome::Started
        );
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 5, 2),
            ConsumeEventOutcome::MarkedFollowUp
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 1, 5, 5),
            ConsumePollOutcome::Retry
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 1, 5, 1),
            ConsumePollOutcome::ExpireAndClear
        );

        // Back-to-back eats 1 -> 2 -> 3 with follow-up arriving before stack decrement.
        active = Some(PendingConsume {
            token: 10,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 5,
            saw_follow_up: false,
        });
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 5, 11),
            ConsumeEventOutcome::MarkedFollowUp
        );
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 10, 4, 8),
            ConsumePollOutcome::AwardAndRearm
        );
        awards += 1;
        active = Some(PendingConsume {
            token: 11,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 4,
            saw_follow_up: false,
        });
        assert_eq!(
            apply_consume_event(&mut active, "enchanted_golden_apple", 3, 12),
            ConsumeEventOutcome::AwardPreviousAndRestart
        );
        awards += 1;
        assert_eq!(active.as_ref().map(|e| (e.token, e.before_count)), Some((12, 3)));
        assert_eq!(
            evaluate_consume_poll(active.as_ref(), 12, 2, 8),
            ConsumePollOutcome::AwardAndClear
        );
        awards += 1;
        assert_eq!(awards, 3);

        // Last item (1 -> 0) never re-arms even if follow-up was seen.
        let last = PendingConsume {
            token: 20,
            item_key: "enchanted_golden_apple".to_string(),
            before_count: 1,
            saw_follow_up: true,
        };
        assert_eq!(
            evaluate_consume_poll(Some(&last), 20, 0, 8),
            ConsumePollOutcome::AwardAndClear
        );
        assert_eq!(
            evaluate_consume_poll(Some(&last), 19, 0, 8),
            ConsumePollOutcome::Stale
        );
    }
}

pub const CONSUME_FIRST_CHECK_TICKS: u64 = 1;
pub const CONSUME_POLL_INTERVAL_TICKS: u64 = 2;
// Covers the 32-tick vanilla eat duration (1 + 23 * 2 = 47 ticks) with fast back-to-back detection.
pub const CONSUME_MAX_POLLS: u8 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingConsume {
    pub token: u64,
    pub item_key: String,
    pub before_count: u32,
    pub saw_follow_up: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumeEventOutcome {
    Started,
    MarkedFollowUp,
    AwardPreviousAndRestart,
    AwardPreviousAndClear,
    IgnoredEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumePollOutcome {
    AwardAndClear,
    AwardAndRearm,
    Retry,
    ExpireAndClear,
    Stale,
}

pub fn normalize_item_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = if trimmed
        .get(..10)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("minecraft:"))
    {
        &trimmed[10..]
    } else {
        trimmed
    };
    stripped.to_ascii_lowercase()
}

pub fn normalize_item_key_eq(raw: &str, normalized_target: &str) -> bool {
    let trimmed = raw.trim();
    let stripped = if trimmed
        .get(..10)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("minecraft:"))
    {
        &trimmed[10..]
    } else {
        trimmed
    };
    stripped.eq_ignore_ascii_case(normalized_target)
}

pub fn apply_consume_event(
    slot: &mut Option<PendingConsume>,
    item_key: &str,
    current_count: u32,
    next_token: u64,
) -> ConsumeEventOutcome {
    if let Some(entry) = slot.as_mut()
        && entry.item_key == item_key
    {
        if current_count < entry.before_count {
            if current_count == 0 {
                *slot = None;
                return ConsumeEventOutcome::AwardPreviousAndClear;
            }
            *slot = Some(PendingConsume {
                token: next_token,
                item_key: item_key.to_string(),
                before_count: current_count,
                saw_follow_up: false,
            });
            return ConsumeEventOutcome::AwardPreviousAndRestart;
        }
        entry.saw_follow_up = true;
        return ConsumeEventOutcome::MarkedFollowUp;
    }
    if current_count == 0 {
        return ConsumeEventOutcome::IgnoredEmpty;
    }
    *slot = Some(PendingConsume {
        token: next_token,
        item_key: item_key.to_string(),
        before_count: current_count,
        saw_follow_up: false,
    });
    ConsumeEventOutcome::Started
}

pub fn evaluate_consume_poll(
    active: Option<&PendingConsume>,
    token: u64,
    after_count: u32,
    polls_left: u8,
) -> ConsumePollOutcome {
    let Some(entry) = active else {
        return ConsumePollOutcome::Stale;
    };
    if entry.token != token {
        return ConsumePollOutcome::Stale;
    }
    if after_count < entry.before_count {
        if entry.saw_follow_up && after_count > 0 {
            return ConsumePollOutcome::AwardAndRearm;
        }
        return ConsumePollOutcome::AwardAndClear;
    }
    if polls_left <= 1 {
        ConsumePollOutcome::ExpireAndClear
    } else {
        ConsumePollOutcome::Retry
    }
}
