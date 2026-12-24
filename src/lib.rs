mod config;
mod gui;
mod quests;
mod storage;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::{
    Context, EntityType, EventHandler, EventPriority, EventRef, Inventory, ItemStack, ItemStackExt,
    Plugin, PluginMetadata, Result, Screen, Server, TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    common::{GameMode, RgbColor},
    events::{
        BlockBreakEvent, BlockPlaceEvent, EntityDamageByEntityEvent, EntityDeathEvent,
        InventoryClickEvent, InventoryCloseEvent, PlayerExpChangeEvent, PlayerFishEvent,
        PlayerHarvestBlockEvent, PlayerItemConsumeEvent, PlayerDropItemEvent, PlayerJoinEvent, PlayerLeaveEvent,
    },
    host::{
        event::PlayerFishState,
        sounds::{Sound, SoundCategory},
    },
    particles::Particle,
    permission::{Permission, PermissionDefault, PermissionLevel},
    player::Player,
    register_plugin, scheduler, server,
    uuid::Uuid,
    world,
};
use tracing::{info, warn};

use crate::config::{Lang, PluginConfig, SoundPreset, load_or_create_config, tr};
use crate::gui::{
    QUEST_SLOTS, SLOT_CLAIM_ALL, SLOT_CLOSE, SLOT_TAB_DAILY, SLOT_TAB_WEEKLY, build_quest_slots,
    create_quest_gui, scaled_reward_item, scaled_skill_points, scaled_skill_xp, target_of,
};
use crate::quests::{
    CONSUME_FIRST_CHECK_TICKS, CONSUME_MAX_POLLS, CONSUME_POLL_INTERVAL_TICKS, ConsumeEventOutcome,
    ConsumePollOutcome, PendingConsume, Period, PlayerQuestState, QUESTS_PER_PERIOD,
    QuestObjective, QuestTemplate, apply_consume_event, classify_block, evaluate_consume_poll,
    format_duration, is_crop_mature, normalize_item_key, secs_until_next_day,
    secs_until_next_week,
};
use crate::storage::{load_quests, save_quests};

type UuidKey = (u64, u64);
type BlockKey = (String, i32, i32, i32);

const PLUGIN_AUTHOR: &str = "JustSEMI";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PLUGIN_BUILD: u32 = 7;
const PERM_USE: &str = "nxquests:use";
const PERM_ADMIN: &str = "nxquests:admin";
const MAX_TRACKED_HITS: usize = 512;
const HIT_TTL_SECS: u64 = 30;
const MAX_PLACED_BLOCKS: usize = 4096;
const MAX_NXSKILLS_XP_CMD: u64 = 50_000;
const MAX_NXSKILLS_PTS_CMD: u32 = 50;

const COLOR_CREAM: RgbColor = RgbColor { r: 0xD9, g: 0xD2, b: 0xC5 };
const COLOR_ACCENT: RgbColor = RgbColor { r: 0xF2, g: 0xC9, b: 0x4C };
const COLOR_MUTED: RgbColor = RgbColor { r: 0xA6, g: 0x9E, b: 0x92 };
const COLOR_WARN: RgbColor = RgbColor { r: 0xE0, g: 0x6C, b: 0x5A };
const COLOR_DONE: RgbColor = RgbColor { r: 0x7A, g: 0xC2, b: 0x6F };

struct OpenMenuState {
    period: Period,
    inv: Arc<Inventory>,
}

struct PlacedBlockCache {
    order: VecDeque<BlockKey>,
    set: HashSet<BlockKey>,
}

impl PlacedBlockCache {
    fn new() -> Self {
        Self {
            order: VecDeque::new(),
            set: HashSet::new(),
        }
    }

    fn record(&mut self, key: BlockKey) {
        if self.set.contains(&key) {
            return;
        }
        if self.order.len() >= MAX_PLACED_BLOCKS
            && let Some(oldest) = self.order.pop_front()
        {
            self.set.remove(&oldest);
        }
        self.set.insert(key.clone());
        self.order.push_back(key);
    }

    fn take(&mut self, key: &BlockKey) -> bool {
        if !self.set.remove(key) {
            return false;
        }
        if let Some(idx) = self.order.iter().rposition(|k| k == key) {
            self.order.remove(idx);
        }
        true
    }
}

static CONFIG: LazyLock<Mutex<PluginConfig>> =
    LazyLock::new(|| Mutex::new(PluginConfig::default()));
static DATA_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));
static OPEN_MENUS: LazyLock<Mutex<HashMap<UuidKey, OpenMenuState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PLACED_BLOCKS: LazyLock<Mutex<PlacedBlockCache>> =
    LazyLock::new(|| Mutex::new(PlacedBlockCache::new()));
static RECENT_HITS: LazyLock<Mutex<HashMap<i32, (Uuid, u64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn is_nxskills_loaded(server_ref: &Server) -> bool {
    server_ref
        .get_all_permissions()
        .into_iter()
        .any(|p| p.node == "nxskills:use")
}

fn find_online_player_by_name(server_ref: &Server, target_name: &str) -> Option<Player> {
    server_ref
        .get_all_players()
        .into_iter()
        .find(|p| p.get_name().eq_ignore_ascii_case(target_name))
}

fn is_hostile_mob(entity_type: EntityType) -> bool {
    matches!(
        entity_type,
        EntityType::Blaze
            | EntityType::Bogged
            | EntityType::Breeze
            | EntityType::CaveSpider
            | EntityType::Creaking
            | EntityType::Creeper
            | EntityType::Drowned
            | EntityType::ElderGuardian
            | EntityType::EnderDragon
            | EntityType::Enderman
            | EntityType::Endermite
            | EntityType::Evoker
            | EntityType::Frostbite
            | EntityType::Ghast
            | EntityType::Giant
            | EntityType::Guardian
            | EntityType::Hoglin
            | EntityType::Husk
            | EntityType::Illusioner
            | EntityType::MagmaCube
            | EntityType::Parched
            | EntityType::Phantom
            | EntityType::Piglin
            | EntityType::PiglinBrute
            | EntityType::Pillager
            | EntityType::Ravager
            | EntityType::Shulker
            | EntityType::Silverfish
            | EntityType::Skeleton
            | EntityType::Slime
            | EntityType::Spider
            | EntityType::Stray
            | EntityType::SulfurCube
            | EntityType::Vex
            | EntityType::Vindicator
            | EntityType::Warden
            | EntityType::Witch
            | EntityType::Wither
            | EntityType::WitherSkeleton
            | EntityType::Zoglin
            | EntityType::Zombie
            | EntityType::ZombieVillager
            | EntityType::ZombifiedPiglin
    )
}

fn uuid_key(id: Uuid) -> UuidKey {
    (id.high, id.low)
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn current_config() -> PluginConfig {
    CONFIG.lock().map(|g| g.clone()).unwrap_or_default()
}

fn current_data_dir() -> Option<PathBuf> {
    DATA_DIR.lock().ok()?.clone()
}

fn rgb_text(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).italic(false)
}

fn play_sound_preset(player: &Player, preset: SoundPreset, volume: f32, pitch: f32) {
    let sound = match preset {
        SoundPreset::Levelup => Sound::EntityPlayerLevelup,
        SoundPreset::Challenge => Sound::UiToastChallengeComplete,
        SoundPreset::Chime => Sound::BlockAmethystBlockChime,
        SoundPreset::Orb => Sound::EntityExperienceOrbPickup,
        SoundPreset::None => return,
    };
    player.play_sound(sound, SoundCategory::Players, volume, pitch);
}

async fn open_menu(
    player: &Player,
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    nxskills_active: bool,
) {
    let key = uuid_key(player.get_id());
    let (gui, inv) = create_quest_gui(state, cfg, period, now_unix_secs(), nxskills_active).await;
    if let Ok(mut menus) = OPEN_MENUS.lock() {
        menus.insert(
            key,
            OpenMenuState {
                period,
                inv: Arc::new(inv),
            },
        );
    }
    player.open_gui(gui).await;
}

async fn refresh_menu(
    player: &Player,
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    nxskills_active: bool,
) {
    let key = uuid_key(player.get_id());
    let inv = {
        let Ok(mut menus) = OPEN_MENUS.lock() else {
            return;
        };
        let Some(menu) = menus.get_mut(&key) else {
            drop(menus);
            open_menu(player, state, cfg, period, nxskills_active).await;
            return;
        };
        menu.period = period;
        Arc::clone(&menu.inv)
    };
    let slots = build_quest_slots(state, cfg, period, now_unix_secs(), nxskills_active).await;
    inv.set_all_items(slots).await;
    player.get_inventory().sync();
}

async fn grant_quest_reward(
    server_ref: &Server,
    player: &Player,
    state: &mut PlayerQuestState,
    cfg: &PluginConfig,
    q: &QuestTemplate,
) {
    let (r_item, r_count) = scaled_reward_item(q, cfg);
    if r_count > 0 {
        let item = ItemStack::of(r_item, r_count);
        player.get_inventory().give_item(item, true).await;
    }

    let player_name = player.get_name();
    if cfg.skillstree_integration {
        if is_nxskills_loaded(server_ref) {
            let raw_xp = scaled_skill_xp(q, cfg);
            let xp = raw_xp.min(MAX_NXSKILLS_XP_CMD);
            if xp > 0 {
                if raw_xp > MAX_NXSKILLS_XP_CMD {
                    warn!(
                        "Quest {} XP reward ({raw_xp}) exceeded NXSkills limit; clamped to {xp}.",
                        q.id
                    );
                }
                state.total_sk_xp = state.total_sk_xp.saturating_add(xp);
                let xp_cmd = format!("sk admin addxp {player_name} {xp} {}", q.branch_en);
                server_ref
                    .execute_command(xp_cmd, server::CommandSender::Console)
                    .await;
            }

            let raw_pts = scaled_skill_points(q, cfg);
            let pts = raw_pts.min(MAX_NXSKILLS_PTS_CMD);
            if pts > 0 {
                if raw_pts > MAX_NXSKILLS_PTS_CMD {
                    warn!(
                        "Quest {} point reward ({raw_pts}) exceeded NXSkills limit; clamped to {pts}.",
                        q.id
                    );
                }
                state.total_sk_pts = state.total_sk_pts.saturating_add(pts);
                let pts_cmd = format!("sk admin grant {player_name} {pts}");
                server_ref
                    .execute_command(pts_cmd, server::CommandSender::Console)
                    .await;
            }
        } else {
            warn!(
                "Skipping NXSkills reward for quest {}: nxskills plugin is not loaded.",
                q.id
            );
        }
    }

    let title = tr(cfg.lang, q.title_en, q.title_id);
    tracing::debug!("{player_name} claimed quest {}", q.id);
    let msg = match cfg.lang {
        Lang::En => format!("Claimed quest: {title}!"),
        Lang::Id => format!("Misi diklaim: {title}!"),
    };
    player.send_system_message(rgb_text(&msg, COLOR_DONE), false);
}

async fn claim_all_ready(
    server_ref: &Server,
    player: &Player,
    state: &mut PlayerQuestState,
    cfg: &PluginConfig,
) -> usize {
    let mut claimed = 0usize;
    for period in [Period::Daily, Period::Weekly] {
        for i in 0..QUESTS_PER_PERIOD {
            if let Some(q) = state.try_claim_with(period, i, |qt| target_of(qt, cfg)) {
                grant_quest_reward(server_ref, player, state, cfg, q).await;
                claimed += 1;
            }
        }
    }
    if claimed > 0 {
        save_quests(player, state).await;
        play_sound_preset(player, cfg.quest_claim_sound, 0.85, 1.0);
        if cfg.quest_claim_particles {
            let pos = player.get_position();
            player.spawn_particles(
                Particle::HappyVillager,
                (pos.0, pos.1 + 1.0, pos.2),
                12,
                (0.45, 0.5, 0.45),
                0.05,
            );
        }
    }
    claimed
}

async fn advance_quest(player: &Player, objective: QuestObjective, amount: u32) {
    let now = now_unix_secs();
    let cfg = current_config();
    let mut state = load_quests(player, now).await;
    let (changed, completed) =
        state.record_progress_with(now, objective, amount, |qt| target_of(qt, &cfg));
    if !changed {
        return;
    }
    save_quests(player, &state).await;
    if !completed.is_empty() {
        play_sound_preset(player, cfg.quest_complete_sound, 0.85, 1.2);
        for q in completed {
            let title = tr(cfg.lang, q.title_en, q.title_id);
            let msg = match cfg.lang {
                Lang::En => format!("Quest complete: {title}. Open /quest to claim."),
                Lang::Id => format!("Misi selesai: {title}. Buka /quest untuk klaim."),
            };
            if cfg.quest_complete_chat {
                player.send_system_message(rgb_text(&msg, COLOR_ACCENT), false);
            }
            if cfg.quest_complete_overlay {
                player.send_system_message(rgb_text(&msg, COLOR_ACCENT), true);
            }
            if cfg.quest_complete_title {
                player.send_title_animation(8, 45, 12);
                player.show_subtitle(
                    rgb_text(
                        &match cfg.lang {
                            Lang::En => format!("{title}  |  /quest"),
                            Lang::Id => format!("{title}  |  /quest"),
                        },
                        COLOR_CREAM,
                    ),
                );
                player.show_title(
                    TextComponent::text(tr(cfg.lang, "QUEST COMPLETE", "MISI SELESAI"))
                        .color_rgb(COLOR_DONE)
                        .bold(true)
                        .italic(false),
                );
            }
        }
    }
}

fn record_hit(entity_id: i32, attacker: Uuid) {
    let now = now_unix_secs();
    let Ok(mut hits) = RECENT_HITS.lock() else {
        return;
    };
    hits.retain(|_, (_, ts)| now.saturating_sub(*ts) <= HIT_TTL_SECS);
    if hits.len() >= MAX_TRACKED_HITS && !hits.contains_key(&entity_id) {
        if let Some(oldest_id) = hits
            .iter()
            .min_by_key(|(_, (_, ts))| *ts)
            .map(|(&id, _)| id)
        {
            hits.remove(&oldest_id);
        }
    }
    hits.insert(entity_id, (attacker, now));
}

fn take_hit(entity_id: i32) -> Option<Uuid> {
    let now = now_unix_secs();
    let (attacker, ts) = RECENT_HITS.lock().ok()?.remove(&entity_id)?;
    (now.saturating_sub(ts) <= HIT_TTL_SECS).then_some(attacker)
}

struct QuestOpenCmd {
    period: Period,
}

impl CommandHandler for QuestOpenCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server_ref: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(cfg.lang, "Only players can open /quest.", "Perintah /quest hanya untuk pemain."),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let state = load_quests(&player, now_unix_secs()).await;
        let nxskills_active = cfg.skillstree_integration && is_nxskills_loaded(&server_ref);
        open_menu(&player, &state, &cfg, self.period, nxskills_active).await;
        Ok(1)
    }
}

struct QuestClaimCmd;

impl CommandHandler for QuestClaimCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server_ref: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(cfg.lang, "Only players can use /quest claim.", "Perintah ini hanya untuk pemain."),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let mut state = load_quests(&player, now_unix_secs()).await;
        let count = claim_all_ready(&server_ref, &player, &mut state, &cfg).await;
        if count == 0 {
            sender.send_message(rgb_text(
                tr(cfg.lang, "No completed quests ready to claim.", "Belum ada misi yang siap diklaim."),
                COLOR_MUTED,
            ));
            return Ok(0);
        }
        let msg = match cfg.lang {
            Lang::En => format!("Claimed {count} quest reward(s)."),
            Lang::Id => format!("{count} hadiah misi berhasil diklaim."),
        };
        sender.send_message(rgb_text(&msg, COLOR_DONE));
        Ok(count as i32)
    }
}

struct QuestInfoCmd;

impl CommandHandler for QuestInfoCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let cfg = current_config();
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(cfg.lang, "Only players can use /quest info.", "Perintah ini hanya untuk pemain."),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let now = now_unix_secs();
        let state = load_quests(&player, now).await;
        let (d_done, w_done) = state.done_counts();
        sender.send_message(rgb_text(
            &format!(
                "Daily: {d_done}/{QUESTS_PER_PERIOD} ({}) | Weekly: {w_done}/{QUESTS_PER_PERIOD} ({})",
                format_duration(secs_until_next_day(now)),
                format_duration(secs_until_next_week(now)),
            ),
            COLOR_ACCENT,
        ));
        sender.send_message(rgb_text(
            &format!(
                "{}: {} | {}: {} XP, {} pts",
                tr(cfg.lang, "Total claimed", "Total diklaim"),
                state.total_done,
                tr(cfg.lang, "NXSkills rewards", "Hadiah NXSkills"),
                state.total_sk_xp,
                state.total_sk_pts,
            ),
            COLOR_CREAM,
        ));
        Ok(1)
    }
}

struct QuestVersionCmd;

impl CommandHandler for QuestVersionCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let lang = current_config().lang;
        sender.send_message(
            TextComponent::text(&format!("NXQuests v{PLUGIN_VERSION} (build {PLUGIN_BUILD})"))
                .color_rgb(COLOR_ACCENT)
                .bold(true)
                .italic(false)
                .add_child(rgb_text(&format!(" by {PLUGIN_AUTHOR}"), COLOR_CREAM)),
        );
        sender.send_message(rgb_text(
            tr(
                lang,
                "Daily & Weekly quests (requires NXCore; optional NXSkills bridge).",
                "Misi Harian & Mingguan (wajib NXCore; integrasi opsional NXSkills).",
            ),
            COLOR_MUTED,
        ));
        Ok(1)
    }
}

struct QuestHelpCmd;

impl CommandHandler for QuestHelpCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        let lang = current_config().lang;
        sender.send_message(
            TextComponent::text(&format!("NXQuests v{PLUGIN_VERSION} by {PLUGIN_AUTHOR}"))
                .color_rgb(COLOR_ACCENT)
                .bold(true)
                .italic(false),
        );
        let lines = match lang {
            Lang::En => [
                "/nxquests : open Daily quests board",
                "/nxquests help : show command help",
                "/nxquests daily : open Daily quests",
                "/nxquests weekly : open Weekly quests",
                "/nxquests claim : claim all finished quests",
                "/nxquests info : check progress and reset timers",
                "/nxquests version : show version and author",
                "Aliases: /quest, /quests, /q",
            ],
            Lang::Id => [
                "/nxquests : buka papan Misi Harian",
                "/nxquests help : tampilkan bantuan perintah",
                "/nxquests daily : buka Misi Harian",
                "/nxquests weekly : buka Misi Mingguan",
                "/nxquests claim : klaim semua misi yang selesai",
                "/nxquests info : cek progres dan waktu reset",
                "/nxquests version : info versi dan pembuat",
                "Alias: /quest, /quests, /q",
            ],
        };
        for line in lines {
            sender.send_message(rgb_text(line, COLOR_CREAM));
        }
        if sender.is_console() || sender.has_permission(PERM_ADMIN.to_string()).await {
            sender.send_message(rgb_text(
                "/nxquests admin reload | /nxquests admin reroll <player>",
                COLOR_MUTED,
            ));
        }
        Ok(1)
    }
}

struct QuestAdminReloadCmd;

impl CommandHandler for QuestAdminReloadCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().lang;
        let Some(dir) = current_data_dir() else {
            return Err(CommandError::CommandFailed(rgb_text(
                tr(lang, "Plugin data folder is not available.", "Folder data plugin belum tersedia."),
                COLOR_WARN,
            )));
        };
        match load_or_create_config(&dir) {
            Ok(cfg) => {
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = cfg.clone();
                }
                sender.send_message(rgb_text(
                    tr(cfg.lang, "NXQuests config.toml reloaded.", "config.toml NXQuests dimuat ulang."),
                    COLOR_ACCENT,
                ));
                Ok(1)
            }
            Err(err) => Err(CommandError::CommandFailed(rgb_text(&err, COLOR_WARN))),
        }
    }
}

struct QuestAdminRerollCmd;

impl CommandHandler for QuestAdminRerollCmd {
    async fn handle(
        &self,
        sender: CommandSender,
        server_ref: Server,
        args: ConsumedArgs,
    ) -> std::result::Result<i32, CommandError> {
        if !sender.is_console() && !sender.has_permission(PERM_ADMIN.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().lang;
        let target_name = match args.get_value("player") {
            Arg::Simple(s) => s,
            _ => {
                return Err(CommandError::CommandFailed(rgb_text(
                    tr(lang, "Invalid player name.", "Nama pemain tidak valid."),
                    COLOR_WARN,
                )));
            }
        };
        let Some(target) = find_online_player_by_name(&server_ref, &target_name) else {
            return Err(CommandError::CommandFailed(rgb_text(
                &match lang {
                    Lang::En => format!("Player {target_name} is not online."),
                    Lang::Id => format!("Pemain {target_name} tidak sedang online."),
                },
                COLOR_WARN,
            )));
        };
        let now = now_unix_secs();
        let mut state = load_quests(&target, now).await;
        state.reroll(now);
        save_quests(&target, &state).await;
        sender.send_message(rgb_text(
            &match lang {
                Lang::En => format!("Rerolled Daily & Weekly quests for {target_name}."),
                Lang::Id => format!("Misi Harian & Mingguan milik {target_name} diacak ulang."),
            },
            COLOR_ACCENT,
        ));
        Ok(1)
    }
}

struct JoinHandler;

impl EventHandler<PlayerJoinEvent> for JoinHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let now = now_unix_secs();
        let state = load_quests(&ev.player, now).await;
        save_quests(&ev.player, &state).await;
        let cfg = current_config();
        if !cfg.join_ready_reminder {
            return;
        }
        let ready = state.ready_count_with(|qt| target_of(qt, &cfg));
        if ready > 0 {
            let msg = match cfg.lang {
                Lang::En => format!("You have {ready} quest reward(s) ready. Open /quest."),
                Lang::Id => format!("Ada {ready} hadiah misi siap diklaim. Buka /quest."),
            };
            ev.player.send_system_message(rgb_text(&msg, COLOR_ACCENT), false);
        }
    }
}

struct LeaveHandler;

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        if let Ok(mut menus) = OPEN_MENUS.lock() {
            menus.remove(&key);
        }
        clear_pending_consume(&key);
    }
}

struct InventoryCloseHandler;

impl EventHandler<InventoryCloseEvent> for InventoryCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        if let Ok(mut menus) = OPEN_MENUS.lock() {
            menus.remove(&key);
        }
        clear_pending_consume(&key);
    }
}

struct InventoryClickHandler;

impl EventHandler<InventoryClickEvent> for InventoryClickHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let player_id = ev.player.get_id();
        let key = uuid_key(player_id);
        clear_pending_consume(&key);

        let period = {
            let Ok(menus) = OPEN_MENUS.lock() else { return };
            let Some(menu) = menus.get(&key) else { return };
            menu.period
        };

        ev.cancelled = true;
        let raw_slot = ev.raw_slot;
        let window_ok = ev.window_type == Some(Screen::Generic9x6);
        let _ = event.set(ev);

        if !window_ok || !(0..54).contains(&raw_slot) {
            return;
        }
        let Some(player) = server_ref.get_player_by_uuid(player_id) else {
            return;
        };
        let slot = raw_slot as u32;

        if slot == SLOT_CLOSE {
            if let Ok(mut menus) = OPEN_MENUS.lock() {
                menus.remove(&key);
            }
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.5, 1.0);
            player.close_inventory().await;
            return;
        }

        let cfg = current_config();
        let nxskills_active = cfg.skillstree_integration && is_nxskills_loaded(&server_ref);
        let mut state = load_quests(&player, now_unix_secs()).await;

        if slot == SLOT_TAB_DAILY {
            if period != Period::Daily {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.1);
                refresh_menu(&player, &state, &cfg, Period::Daily, nxskills_active).await;
            }
            return;
        }
        if slot == SLOT_TAB_WEEKLY {
            if period != Period::Weekly {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.1);
                refresh_menu(&player, &state, &cfg, Period::Weekly, nxskills_active).await;
            }
            return;
        }
        if slot == SLOT_CLAIM_ALL {
            let claimed = claim_all_ready(&server_ref, &player, &mut state, &cfg).await;
            if claimed == 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
            } else {
                refresh_menu(&player, &state, &cfg, period, nxskills_active).await;
            }
            return;
        }

        if let Some(q_idx) = QUEST_SLOTS.iter().position(|&s| s == slot) {
            if let Some(q) = state.try_claim_with(period, q_idx, |qt| target_of(qt, &cfg)) {
                grant_quest_reward(&server_ref, &player, &mut state, &cfg, q).await;
                save_quests(&player, &state).await;
                play_sound_preset(&player, cfg.quest_claim_sound, 0.85, 1.1);
                if cfg.quest_claim_particles {
                    let pos = player.get_position();
                    player.spawn_particles(
                        Particle::HappyVillager,
                        (pos.0, pos.1 + 1.0, pos.2),
                        10,
                        (0.4, 0.45, 0.4),
                        0.04,
                    );
                }
                refresh_menu(&player, &state, &cfg, period, nxskills_active).await;
            } else {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.55, 1.0);
            }
        }
    }
}

struct BlockPlaceHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || !current_config().anti_exploit_placed_blocks {
            return;
        }
        let key = (
            ev.player.get_world().get_id(),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.record(key);
        }
    }
}

struct BlockBreakHandler;

impl EventHandler<BlockBreakEvent> for BlockBreakHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockBreakEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let Some(player) = ev.player else { return };
        let cfg = current_config();
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }
        if cfg.anti_exploit_placed_blocks {
            let block_key = (
                ev.target_world.get_id(),
                ev.block_pos.x,
                ev.block_pos.y,
                ev.block_pos.z,
            );
            let placed = PLACED_BLOCKS
                .lock()
                .ok()
                .is_some_and(|mut c| c.take(&block_key));
            if placed {
                return;
            }
        }
        let Some((objective, check_age)) = classify_block(&ev.block) else {
            return;
        };
        if check_age {
            let state_id = ev.target_world.get_block_state_id(ev.block_pos);
            let props = world::get_block_properties(state_id);
            if !is_crop_mature(&ev.block, &props) {
                return;
            }
        }
        advance_quest(&player, objective, 1).await;
    }
}

struct HarvestHandler;

impl EventHandler<PlayerHarvestBlockEvent> for HarvestHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerHarvestBlockEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled
            || (current_config().disable_in_creative
                && ev.player.get_gamemode() == GameMode::Creative)
        {
            return;
        }
        advance_quest(&ev.player, QuestObjective::HarvestCrop, 1).await;
    }
}

struct FishHandler;

impl EventHandler<PlayerFishEvent> for FishHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerFishEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled
            || (current_config().disable_in_creative
                && ev.player.get_gamemode() == GameMode::Creative)
            || ev.state != PlayerFishState::CaughtFish
        {
            return;
        }
        advance_quest(&ev.player, QuestObjective::CatchFish, 1).await;
    }
}

// Pumpkin may emit PlayerItemConsumeEvent before a food stack actually shrinks; verify item loss.
static PENDING_CONSUMES: LazyLock<Mutex<HashMap<UuidKey, PendingConsume>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_CONSUME_TOKEN: AtomicU64 = AtomicU64::new(1);

fn clear_pending_consume(key: &UuidKey) {
    if let Ok(mut pending) = PENDING_CONSUMES.lock() {
        pending.remove(key);
    }
}

async fn count_player_item(player: &Player, target_key: &str) -> u32 {
    let inv = player.get_inventory();
    let mut total = 0u32;
    for slot in inv.get_storage_contents() {
        if let Some(item) = slot
            && normalize_item_key(&item.get_registry_key().await) == target_key
        {
            total = total.saturating_add(u32::from(item.get_count().await));
        }
    }
    if let Some(item) = inv.get_off_hand()
        && normalize_item_key(&item.get_registry_key().await) == target_key
    {
        total = total.saturating_add(u32::from(item.get_count().await));
    }
    total
}

fn schedule_consume_poll(player_id: Uuid, token: u64, item_key: String, polls_left: u8, delay: u64) {
    scheduler::schedule_delayed_task(delay, move |server_ref| async move {
        let key = uuid_key(player_id);
        let Some(player) = server_ref.get_player_by_uuid(player_id) else {
            clear_pending_consume(&key);
            return;
        };
        if current_config().disable_in_creative && player.get_gamemode() == GameMode::Creative {
            clear_pending_consume(&key);
            return;
        }
        let after_count = count_player_item(&player, &item_key).await;
        let (outcome, rearm_token) = {
            let Ok(mut pending) = PENDING_CONSUMES.lock() else {
                return;
            };
            let outcome = evaluate_consume_poll(pending.get(&key), token, after_count, polls_left);
            let mut rearm_token = None;
            match outcome {
                ConsumePollOutcome::AwardAndClear | ConsumePollOutcome::ExpireAndClear => {
                    pending.remove(&key);
                }
                ConsumePollOutcome::AwardAndRearm => {
                    let next = NEXT_CONSUME_TOKEN.fetch_add(1, Ordering::Relaxed);
                    pending.insert(
                        key,
                        PendingConsume {
                            token: next,
                            item_key: item_key.clone(),
                            before_count: after_count,
                            saw_follow_up: false,
                        },
                    );
                    rearm_token = Some(next);
                }
                ConsumePollOutcome::Retry | ConsumePollOutcome::Stale => {}
            }
            (outcome, rearm_token)
        };
        match outcome {
            ConsumePollOutcome::AwardAndClear => {
                advance_quest(&player, QuestObjective::EatFood, 1).await;
            }
            ConsumePollOutcome::AwardAndRearm => {
                advance_quest(&player, QuestObjective::EatFood, 1).await;
                if let Some(next_token) = rearm_token {
                    schedule_consume_poll(
                        player_id,
                        next_token,
                        item_key,
                        CONSUME_MAX_POLLS,
                        CONSUME_FIRST_CHECK_TICKS,
                    );
                }
            }
            ConsumePollOutcome::Retry => {
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    polls_left - 1,
                    CONSUME_POLL_INTERVAL_TICKS,
                );
            }
            ConsumePollOutcome::ExpireAndClear | ConsumePollOutcome::Stale => {}
        }
    });
}

struct DropItemHandler;

impl EventHandler<PlayerDropItemEvent> for DropItemHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDropItemEvent>) {
        let Ok(ev) = event.get() else { return };
        if !ev.cancelled {
            clear_pending_consume(&uuid_key(ev.player.get_id()));
        }
    }
}

struct ConsumeHandler;

impl EventHandler<PlayerItemConsumeEvent> for ConsumeHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerItemConsumeEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled
            || (current_config().disable_in_creative
                && ev.player.get_gamemode() == GameMode::Creative)
        {
            return;
        }
        let item_key = normalize_item_key(&ev.item_name);
        if item_key.is_empty() {
            return;
        }
        let player_id = ev.player.get_id();
        let key = uuid_key(player_id);
        let current_count = count_player_item(&ev.player, &item_key).await;
        let token = NEXT_CONSUME_TOKEN.fetch_add(1, Ordering::Relaxed);
        let outcome = {
            let Ok(mut pending) = PENDING_CONSUMES.lock() else {
                return;
            };
            let mut slot = pending.remove(&key);
            let outcome = apply_consume_event(&mut slot, &item_key, current_count, token);
            if let Some(entry) = slot {
                pending.insert(key, entry);
            }
            outcome
        };
        match outcome {
            ConsumeEventOutcome::Started => {
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    CONSUME_MAX_POLLS,
                    CONSUME_FIRST_CHECK_TICKS,
                );
            }
            ConsumeEventOutcome::AwardPreviousAndRestart => {
                advance_quest(&ev.player, QuestObjective::EatFood, 1).await;
                schedule_consume_poll(
                    player_id,
                    token,
                    item_key,
                    CONSUME_MAX_POLLS,
                    CONSUME_FIRST_CHECK_TICKS,
                );
            }
            ConsumeEventOutcome::AwardPreviousAndClear => {
                advance_quest(&ev.player, QuestObjective::EatFood, 1).await;
            }
            ConsumeEventOutcome::MarkedFollowUp | ConsumeEventOutcome::IgnoredEmpty => {}
        }
    }
}

struct ExpChangeHandler;

impl EventHandler<PlayerExpChangeEvent> for ExpChangeHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerExpChangeEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.amount <= 0
            || (current_config().disable_in_creative
                && ev.player.get_gamemode() == GameMode::Creative)
        {
            return;
        }
        advance_quest(&ev.player, QuestObjective::GainVanillaXp, ev.amount as u32).await;
    }
}

struct DamageHandler;

impl EventHandler<EntityDamageByEntityEvent> for DamageHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let attacker = if let Some(shooter) = ev.shooter_uuid {
            server_ref.get_player_by_uuid(shooter)
        } else {
            server_ref
                .get_all_players()
                .into_iter()
                .find(|p| p.as_entity().get_id() as i32 == ev.damager_id)
        };
        if let Some(player) = attacker
            && ev
                .target_world
                .get_entity_by_id(ev.entity_id)
                .is_some_and(|e| is_hostile_mob(e.get_type()))
        {
            record_hit(ev.entity_id, player.get_id());
        }
    }
}

struct DeathHandler;

impl EventHandler<EntityDeathEvent> for DeathHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, EntityDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(attacker_uuid) = take_hit(ev.entity_id) else {
            return;
        };
        let Some(player) = server_ref.get_player_by_uuid(attacker_uuid) else {
            return;
        };
        if current_config().disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }
        advance_quest(&player, QuestObjective::KillMob, 1).await;
    }
}

struct NxQuestsPlugin;

impl Plugin for NxQuestsPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "nxquests".into(),
            version: PLUGIN_VERSION.into(),
            authors: vec![PLUGIN_AUTHOR.into()],
            description: "Daily and Weekly quest board (requires NXCore) with Chest GUI, EN/ID support, and optional NXSkills reward bridge by JustSEMI.".into(),
            dependencies: vec!["nxcore".into()],
            permissions: vec!["fs.read.data".into(), "fs.write.data".into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_dir = PathBuf::from(context.get_data_folder());
        if let Ok(mut slot) = DATA_DIR.lock() {
            *slot = Some(data_dir.clone());
        }
        match load_or_create_config(&data_dir) {
            Ok(cfg) => {
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = cfg;
                }
            }
            Err(err) => warn!("{err} (path: {}); using default config.", data_dir.display()),
        }

        context.register_permission(&Permission {
            node: PERM_USE.to_string(),
            description: "Open and claim NXQuests missions".to_string(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;
        context.register_permission(&Permission {
            node: PERM_ADMIN.to_string(),
            description: "Reload NXQuests config and reroll player quests".to_string(),
            default: PermissionDefault::Op(PermissionLevel::Two),
            children: Vec::new(),
        })?;

        let names = vec![
            "nxquests".to_string(),
            "quest".to_string(),
            "quests".to_string(),
            "q".to_string(),
        ];
        let reroll_target =
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(QuestAdminRerollCmd);
        let admin_node = CommandNode::literal("admin")
            .then(CommandNode::literal("reload").execute(QuestAdminReloadCmd))
            .then(CommandNode::literal("reroll").then(reroll_target));

        let cmd = Command::new(&names, "Open the NXQuests Daily & Weekly Quest Board")
            .then(CommandNode::literal("daily").execute(QuestOpenCmd {
                period: Period::Daily,
            }))
            .then(CommandNode::literal("weekly").execute(QuestOpenCmd {
                period: Period::Weekly,
            }))
            .then(CommandNode::literal("claim").execute(QuestClaimCmd))
            .then(CommandNode::literal("info").execute(QuestInfoCmd))
            .then(CommandNode::literal("version").execute(QuestVersionCmd))
            .then(CommandNode::literal("ver").execute(QuestVersionCmd))
            .then(CommandNode::literal("help").execute(QuestHelpCmd))
            .then(admin_node)
            .execute(QuestOpenCmd {
                period: Period::Daily,
            });
        context.register_command(cmd, PERM_USE.to_string()).await;

        context.register_event_handler::<PlayerJoinEvent, _>(JoinHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerLeaveEvent, _>(LeaveHandler, EventPriority::Normal, false);
        context.register_event_handler::<InventoryCloseEvent, _>(InventoryCloseHandler, EventPriority::Normal, false);
        context.register_event_handler::<InventoryClickEvent, _>(InventoryClickHandler, EventPriority::High, true);
        context.register_event_handler::<BlockPlaceEvent, _>(BlockPlaceHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockBreakEvent, _>(BlockBreakHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerHarvestBlockEvent, _>(HarvestHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerFishEvent, _>(FishHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerDropItemEvent, _>(DropItemHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerItemConsumeEvent, _>(ConsumeHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerExpChangeEvent, _>(ExpChangeHandler, EventPriority::Normal, false);
        context.register_event_handler::<EntityDamageByEntityEvent, _>(DamageHandler, EventPriority::Normal, true);
        context.register_event_handler::<EntityDeathEvent, _>(DeathHandler, EventPriority::Normal, false);

        info!("NXQuests v{PLUGIN_VERSION} (build {PLUGIN_BUILD}) by {PLUGIN_AUTHOR} loaded (requires NXCore; Daily & Weekly quests). Run /nxquests help in-game.");
        Ok(())
    }
}

register_plugin!(NxQuestsPlugin);
