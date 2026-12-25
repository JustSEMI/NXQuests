use pumpkin_plugin_api::{
    Inventory, ItemStack, ItemStackExt, Screen,
    common::RgbColor,
    gui::Gui,
    text::TextComponent,
};

use crate::config::{Lang, PluginConfig, tr};
use crate::quests::{
    Period, PlayerQuestState, QUESTS_PER_PERIOD, QuestTemplate, format_duration,
    secs_until_next_day, secs_until_next_week,
};

pub const SLOT_PROFILE: u32 = 0;
pub const SLOT_TAB_DAILY: u32 = 3;
pub const SLOT_HEADER: u32 = 4;
pub const SLOT_TAB_WEEKLY: u32 = 5;
pub const SLOT_CLAIM_ALL: u32 = 8;
pub const QUEST_SLOTS: [u32; QUESTS_PER_PERIOD] = [20, 21, 22, 23, 24];
pub const SLOT_LINK_STATUS: u32 = 40;
pub const SLOT_INFO: u32 = 49;
pub const SLOT_CLOSE: u32 = 53;

const ACCENT_READY: RgbColor = RgbColor { r: 0xF2, g: 0xC9, b: 0x4C };
const ACCENT_DAILY: RgbColor = RgbColor { r: 0x78, g: 0xB7, b: 0xC7 };
const ACCENT_WEEKLY: RgbColor = RgbColor { r: 0xE3, g: 0x9A, b: 0x4B };
const ACCENT_DONE: RgbColor = RgbColor { r: 0x7A, g: 0xC2, b: 0x6F };
const TEXT_CREAM: RgbColor = RgbColor { r: 0xD9, g: 0xD2, b: 0xC5 };
const TEXT_MUTED: RgbColor = RgbColor { r: 0xA6, g: 0x9E, b: 0x92 };
const TEXT_LOCKED: RgbColor = RgbColor { r: 0x8C, g: 0x85, b: 0x7B };
const BAR_EMPTY: RgbColor = RgbColor { r: 0x6E, g: 0x67, b: 0x5E };
const TITLE_CHARCOAL: RgbColor = RgbColor { r: 0x35, g: 0x31, b: 0x2C };

fn plain(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).italic(false)
}

fn colored_bar(
    label: &str,
    current: u64,
    target: u64,
    width: usize,
    fill: RgbColor,
    suffix: &str,
) -> TextComponent {
    let filled = if target == 0 {
        width
    } else {
        ((current.min(target) as f64 / target as f64) * width as f64)
            .round()
            .min(width as f64) as usize
    };
    let empty = width - filled;
    TextComponent::text(label)
        .color_rgb(TEXT_MUTED)
        .italic(false)
        .add_child(TextComponent::text(&"|".repeat(filled)).color_rgb(fill).italic(false))
        .add_child(TextComponent::text(&"|".repeat(empty)).color_rgb(BAR_EMPTY).italic(false))
        .add_child(TextComponent::text(suffix).color_rgb(TEXT_CREAM).italic(false))
}

async fn make_item(
    item_key: &str,
    count: u8,
    name: TextComponent,
    lore: Vec<TextComponent>,
    glint: bool,
) -> ItemStack {
    let item = ItemStack::of(item_key, count.max(1));
    item.set_custom_name(Some(name)).await;
    if !lore.is_empty() {
        item.set_lore(lore).await;
    }
    if glint {
        item.set_enchantment_glint_override(Some(true)).await;
    }
    item
}

async fn pane(key: &str, label: &str) -> ItemStack {
    make_item(key, 1, plain(label, TEXT_LOCKED), Vec::new(), false).await
}

fn branch_display(key: &str, lang: Lang) -> &'static str {
    match (key, lang) {
        ("mining", Lang::En) => "Mining",
        ("mining", Lang::Id) => "Tambang",
        ("digger", Lang::En) => "Digger",
        ("digger", Lang::Id) => "Penggali",
        ("combat", Lang::En) => "Combat",
        ("combat", Lang::Id) => "Tempur",
        ("woodcutting", Lang::En) => "Woodcutting",
        ("woodcutting", Lang::Id) => "Penebang",
        ("farming", Lang::En) => "Farming",
        ("farming", Lang::Id) => "Tani",
        ("fishing", Lang::En) => "Fishing",
        ("fishing", Lang::Id) => "Pancing",
        ("survival", Lang::En) => "Survival",
        ("survival", Lang::Id) => "Bertahan",
        _ => "NXSkills",
    }
}

pub fn target_of(q: &QuestTemplate, cfg: &PluginConfig) -> u32 {
    cfg.effective_target(q.id, q.target, q.period == Period::Daily)
}

pub fn scaled_skill_xp(q: &QuestTemplate, cfg: &PluginConfig) -> u64 {
    cfg.effective_skill_xp(q.id, q.skill_xp, q.period == Period::Daily)
}

pub fn scaled_skill_points(q: &QuestTemplate, cfg: &PluginConfig) -> u32 {
    cfg.effective_skill_points(q.id, q.skill_points, q.period == Period::Daily)
}

pub fn scaled_reward_item<'a>(q: &QuestTemplate, cfg: &'a PluginConfig) -> (&'a str, u8)
where
    'static: 'a,
{
    cfg.effective_reward_item(q.id, q.reward_item, q.reward_count, q.period == Period::Daily)
}

async fn quest_item(
    q: &QuestTemplate,
    progress: u32,
    claimed: bool,
    cfg: &PluginConfig,
    nxskills_active: bool,
    economy_active: bool,
) -> ItemStack {
    let lang = cfg.lang;
    let accent = match q.period {
        Period::Daily => ACCENT_DAILY,
        Period::Weekly => ACCENT_WEEKLY,
    };
    let target = target_of(q, cfg);
    let (r_item, r_count) = scaled_reward_item(q, cfg);
    let title = tr(lang, q.title_en, q.title_id);
    let desc = if target == q.target {
        tr(lang, q.desc_en, q.desc_id).to_string()
    } else {
        tr(lang, q.desc_en, q.desc_id).replace(&q.target.to_string(), &target.to_string())
    };
    let ready = !claimed && progress >= target;

    let (name_text, name_color, bold, icon, glint) = if claimed {
        (
            format!("{title} [{}]", tr(lang, "Claimed", "Diklaim")),
            ACCENT_DONE,
            false,
            "lime_dye",
            false,
        )
    } else if ready {
        (
            format!("{title} [{}]", tr(lang, "Ready!", "Siap!")),
            ACCENT_READY,
            true,
            q.icon,
            true,
        )
    } else {
        (title.to_string(), TEXT_CREAM, false, q.icon, false)
    };

    let mut lore = vec![
        plain(&desc, TEXT_CREAM),
        colored_bar(
            tr(lang, "Progress: ", "Progres: "),
            u64::from(progress),
            u64::from(target),
            12,
            if claimed { ACCENT_DONE } else if ready { ACCENT_READY } else { accent },
            &format!(" {}/{}", progress.min(target), target),
        ),
        plain(tr(lang, "Rewards:", "Hadiah:"), TEXT_MUTED),
    ];
    if r_count > 0 {
        lore.push(plain(
            &format!("  +{}x {}", r_count, r_item.replace('_', " ")),
            TEXT_CREAM,
        ));
    }

    if nxskills_active {
        let xp = scaled_skill_xp(q, cfg).min(crate::MAX_NXSKILLS_XP_CMD);
        let pts = scaled_skill_points(q, cfg).min(crate::MAX_NXSKILLS_PTS_CMD);
        if xp > 0 {
            lore.push(plain(
                &format!("  +{xp} {} XP", branch_display(q.branch_en, lang)),
                accent,
            ));
        }
        if pts > 0 {
            lore.push(plain(
                &format!(
                    "  +{pts} {}",
                    tr(lang, "Skill Point(s)", "Poin Skill")
                ),
                ACCENT_READY,
            ));
        }
    }

    if economy_active {
        let money = cfg.effective_money(q.id, q.period == Period::Daily);
        if money > 0 {
            lore.push(plain(
                &format!("  +{money} {}", tr(lang, "Balance", "Saldo")),
                ACCENT_DONE,
            ));
        }
    }

    let status = if claimed {
        plain(tr(lang, "Reward already claimed.", "Hadiah sudah diklaim."), ACCENT_DONE)
    } else if ready {
        plain(tr(lang, "Click to claim rewards.", "Klik untuk klaim hadiah."), ACCENT_READY)
    } else {
        plain(tr(lang, "Keep playing to finish.", "Lanjutkan aktivitas untuk selesai."), TEXT_LOCKED)
    };
    lore.push(status);

    make_item(
        icon,
        1,
        TextComponent::text(&name_text).color_rgb(name_color).bold(bold).italic(false),
        lore,
        glint,
    )
    .await
}

pub async fn build_quest_slots(
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    now_secs: u64,
    nxskills_active: bool,
    economy_active: bool,
) -> Vec<Option<ItemStack>> {
    let lang = cfg.lang;
    let mut slots: Vec<Option<ItemStack>> = (0..54).map(|_| None).collect();

    let black_pane = pane("black_stained_glass_pane", " ").await;
    for slot in [
        1usize, 2, 6, 7, 9, 17, 18, 26, 27, 35, 36, 44, 45, 46, 47, 48, 50, 51, 52,
    ] {
        slots[slot] = Some(black_pane.clone().await);
    }
    let gray_pane = pane("gray_stained_glass_pane", " ").await;
    for slot in 10usize..=43 {
        if slots[slot].is_none() {
            slots[slot] = Some(gray_pane.clone().await);
        }
    }

    let (d_done, w_done) = state.done_counts();
    let ready = state.ready_count_with(|q| target_of(q, cfg));
    let d_reset = format_duration(secs_until_next_day(now_secs));
    let w_reset = format_duration(secs_until_next_week(now_secs));

    slots[SLOT_PROFILE as usize] = Some(
        make_item(
            "writable_book",
            1,
            TextComponent::text(tr(lang, "Quest Summary", "Ringkasan Misi"))
                .color_rgb(ACCENT_READY)
                .bold(true)
                .italic(false),
            vec![
                plain(
                    &format!("{}: {d_done}/{QUESTS_PER_PERIOD}", tr(lang, "Daily done", "Harian selesai")),
                    ACCENT_DAILY,
                ),
                plain(
                    &format!("{}: {w_done}/{QUESTS_PER_PERIOD}", tr(lang, "Weekly done", "Mingguan selesai")),
                    ACCENT_WEEKLY,
                ),
                plain(
                    &format!("{}: {}", tr(lang, "Total claimed", "Total diklaim"), state.total_done),
                    TEXT_CREAM,
                ),
                plain(
                    &format!("{}: {ready}", tr(lang, "Ready to claim", "Siap diklaim")),
                    if ready > 0 { ACCENT_READY } else { TEXT_MUTED },
                ),
            ],
            false,
        )
        .await,
    );

    slots[SLOT_TAB_DAILY as usize] = Some(
        make_item(
            "clock",
            1,
            TextComponent::text(if period == Period::Daily {
                tr(lang, "Daily Quests [Active]", "Misi Harian [Aktif]")
            } else {
                tr(lang, "Daily Quests", "Misi Harian")
            })
            .color_rgb(if period == Period::Daily { ACCENT_DAILY } else { TEXT_CREAM })
            .bold(period == Period::Daily)
            .italic(false),
            vec![
                plain(&format!("{}: {d_done}/{QUESTS_PER_PERIOD}", tr(lang, "Completed", "Selesai")), TEXT_MUTED),
                plain(&format!("{}: {d_reset}", tr(lang, "Resets in", "Reset dalam")), TEXT_CREAM),
            ],
            period == Period::Daily,
        )
        .await,
    );

    slots[SLOT_HEADER as usize] = Some(
        make_item(
            "lantern",
            1,
            TextComponent::text(tr(lang, "NXQuests", "NXQuests"))
                .color_rgb(ACCENT_READY)
                .bold(true)
                .italic(false),
            vec![
                plain(
                    tr(
                        lang,
                        "Complete Daily & Weekly tasks for rewards.",
                        "Selesaikan misi Harian & Mingguan untuk hadiah.",
                    ),
                    TEXT_CREAM,
                ),
                plain(
                    &format!(
                        "{}: {}",
                        tr(lang, "Viewing", "Menampilkan"),
                        match period {
                            Period::Daily => tr(lang, "Daily", "Harian"),
                            Period::Weekly => tr(lang, "Weekly", "Mingguan"),
                        }
                    ),
                    TEXT_MUTED,
                ),
            ],
            false,
        )
        .await,
    );

    slots[SLOT_TAB_WEEKLY as usize] = Some(
        make_item(
            "compass",
            1,
            TextComponent::text(if period == Period::Weekly {
                tr(lang, "Weekly Quests [Active]", "Misi Mingguan [Aktif]")
            } else {
                tr(lang, "Weekly Quests", "Misi Mingguan")
            })
            .color_rgb(if period == Period::Weekly { ACCENT_WEEKLY } else { TEXT_CREAM })
            .bold(period == Period::Weekly)
            .italic(false),
            vec![
                plain(&format!("{}: {w_done}/{QUESTS_PER_PERIOD}", tr(lang, "Completed", "Selesai")), TEXT_MUTED),
                plain(&format!("{}: {w_reset}", tr(lang, "Resets in", "Reset dalam")), TEXT_CREAM),
            ],
            period == Period::Weekly,
        )
        .await,
    );

    slots[SLOT_CLAIM_ALL as usize] = Some(
        make_item(
            if ready > 0 { "experience_bottle" } else { "glass_bottle" },
            ready.max(1).min(64) as u8,
            TextComponent::text(&format!("{}: {ready}", tr(lang, "Claim All", "Klaim Semua")))
                .color_rgb(if ready > 0 { ACCENT_READY } else { TEXT_MUTED })
                .bold(ready > 0)
                .italic(false),
            vec![plain(
                if ready > 0 {
                    tr(lang, "Click to claim every finished quest.", "Klik untuk klaim semua misi yang selesai.")
                } else {
                    tr(lang, "No completed quests waiting.", "Belum ada misi yang siap diklaim.")
                },
                TEXT_CREAM,
            )],
            ready > 0,
        )
        .await,
    );

    let (templates, progs, claimed_arr) = match period {
        Period::Daily => (state.active_daily(), state.daily_prog, state.daily_claimed),
        Period::Weekly => (state.active_weekly(), state.weekly_prog, state.weekly_claimed),
    };
    for i in 0..QUESTS_PER_PERIOD {
        slots[QUEST_SLOTS[i] as usize] = Some(
            quest_item(templates[i], progs[i], claimed_arr[i], cfg, nxskills_active, economy_active)
                .await,
        );
    }

    slots[SLOT_LINK_STATUS as usize] = Some(
        make_item(
            "nether_star",
            1,
            TextComponent::text(tr(lang, "NXSkills Link", "Koneksi NXSkills"))
                .color_rgb(if nxskills_active {
                    ACCENT_DONE
                } else if cfg.skillstree_integration {
                    ACCENT_READY
                } else {
                    TEXT_LOCKED
                })
                .bold(nxskills_active)
                .italic(false),
            vec![
                plain(
                    if nxskills_active {
                        tr(lang, "Enabled: quests grant XP & Skill Points.", "Aktif: misi memberi XP & Poin Skill.")
                    } else if cfg.skillstree_integration {
                        tr(
                            lang,
                            "Enabled in config, but NXSkills is not loaded.",
                            "Aktif di config, tetapi NXSkills belum dimuat.",
                        )
                    } else {
                        tr(lang, "Disabled in config.toml.", "Dimatikan di config.toml.")
                    },
                    TEXT_CREAM,
                ),
                plain(
                    &format!("{}: {} XP", tr(lang, "Earned XP", "XP terkumpul"), state.total_sk_xp),
                    ACCENT_DAILY,
                ),
                plain(
                    &format!("{}: {}", tr(lang, "Earned Points", "Poin terkumpul"), state.total_sk_pts),
                    ACCENT_READY,
                ),
            ],
            nxskills_active && state.total_sk_xp > 0,
        )
        .await,
    );

    slots[SLOT_INFO as usize] = Some(
        make_item(
            "book",
            1,
            TextComponent::text(tr(lang, "Quest Info", "Info Misi"))
                .color_rgb(ACCENT_READY)
                .bold(true)
                .italic(false),
            vec![
                plain(&format!("{}: {d_reset}", tr(lang, "Daily reset", "Reset harian")), ACCENT_DAILY),
                plain(&format!("{}: {w_reset}", tr(lang, "Weekly reset", "Reset mingguan")), ACCENT_WEEKLY),
                plain("/quest daily | /quest weekly | /quest claim", TEXT_LOCKED),
                plain(
                    &format!("NXQuests v{} by JustSEMI", env!("CARGO_PKG_VERSION")),
                    TEXT_LOCKED,
                ),
            ],
            false,
        )
        .await,
    );

    slots[SLOT_CLOSE as usize] = Some(
        make_item(
            "oak_door",
            1,
            plain(tr(lang, "Close Menu", "Tutup Menu"), TEXT_CREAM),
            vec![plain(tr(lang, "Or press Esc.", "Atau tekan Esc."), TEXT_MUTED)],
            false,
        )
        .await,
    );

    slots
}

pub async fn create_quest_gui(
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    now_secs: u64,
    nxskills_active: bool,
    economy_active: bool,
) -> (Gui, Inventory) {
    let title = TextComponent::text(tr(cfg.lang, "NXQuests", "NXQuests"))
        .color_rgb(TITLE_CHARCOAL)
        .bold(true);
    let gui = Gui::new(Screen::Generic9x6, title);
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let inv = gui.get_inventory().await;
    let slots = build_quest_slots(state, cfg, period, now_secs, nxskills_active, economy_active).await;
    inv.set_all_items(slots).await;
    (gui, inv)
}
