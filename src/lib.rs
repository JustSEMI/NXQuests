mod config;
mod gui;
mod quests;
mod richtext;
mod storage;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::{
    Context, EntityType, EventHandler, EventPriority, EventRef, Inventory, ItemStack, ItemStackExt,
    Plugin,
    PluginMetadata, Result, Screen, Server, TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
        CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
    common::{GameMode, RgbColor},
    events::{
        BlockBreakEvent, BlockDestroyEvent, BlockPistonExtendEvent, BlockPistonRetractEvent,
        BlockPlaceEvent, EntityDamageByEntityEvent, EntityDeathEvent, EntityExplodeEvent,
        InventoryClickEvent, InventoryCloseEvent, InventoryDragEvent, PlayerDeathEvent,
        PlayerDropItemEvent, PlayerExpChangeEvent, PlayerFishEvent, PlayerHarvestBlockEvent,
        PlayerInteractEntityEvent, PlayerItemConsumeEvent, PlayerJoinEvent, PlayerLeaveEvent,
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
use tracing::{debug, error, info, warn};

use crate::config::{Lang, PluginConfig, SoundPreset, load_or_create_config, tr};
use crate::gui::{
    QUEST_SLOTS, SLOT_CLAIM_ALL, SLOT_CLOSE, SLOT_TAB_DAILY, SLOT_TAB_WEEKLY, build_quest_slots,
    create_quest_gui, scaled_reward_item, scaled_skill_points, scaled_skill_xp, target_of,
};
use crate::quests::{
    CONSUME_FIRST_CHECK_TICKS, CONSUME_MAX_POLLS, CONSUME_POLL_INTERVAL_TICKS, ConsumeEventOutcome,
    ConsumePollOutcome, PendingConsume, Period, PlayerQuestState, QUESTS_PER_PERIOD,
    QuestObjective, QuestTemplate, apply_consume_event, classify_block, evaluate_consume_poll,
    format_duration, is_crop_mature, is_edible_food_key, normalize_item_key,
    normalize_item_key_eq, secs_until_next_day, secs_until_next_week,
};
use crate::storage::{load_quests, save_quests};

type UuidKey = (u64, u64);
type BlockKey = (String, i32, i32, i32);
type HitKey = (String, i64);

const PLUGIN_AUTHOR: &str = "JustSEMI";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
const PERM_ROOT: &str = "nxquests:command";
const PERM_MENU: &str = "nxquests:command.menu";
const PERM_CLAIM: &str = "nxquests:command.claim";
const PERM_INFO: &str = "nxquests:command.info";
const PERM_HELP: &str = "nxquests:command.help";
const PERM_REROLL: &str = "nxquests:command.reroll";
const PERM_RELOAD: &str = "nxquests:command.reload";

async fn require_perm(sender: &CommandSender, node: &str) -> std::result::Result<(), CommandError> {
    if sender.is_console() || sender.has_permission(node.to_string()).await {
        Ok(())
    } else {
        Err(CommandError::PermissionDenied)
    }
}
const MAX_TRACKED_HITS: usize = 512;
const HIT_TTL_SECS: u64 = 30;
const MAX_PLACED_BLOCKS: usize = 32_768;
const PLACED_BLOCK_EVICT_HEADROOM: usize = 4_096;
const FLUSH_INTERVAL_TICKS: u64 = 1_200;
const PLUGIN_CAPS_TTL_SECS: u64 = 60;
const MENU_OPEN_GUARD_TICKS: u64 = 3;
pub const MAX_NXSKILLS_XP_CMD: u64 = 50_000;
pub const MAX_NXSKILLS_PTS_CMD: u32 = 50;

const COLOR_CREAM: RgbColor = RgbColor { r: 0xF4, g: 0xF2, b: 0xF8 };
const COLOR_ACCENT: RgbColor = RgbColor { r: 0xB7, g: 0x84, b: 0xF7 };
const COLOR_MUTED: RgbColor = RgbColor { r: 0x9C, g: 0x94, b: 0xA8 };
const COLOR_WARN: RgbColor = RgbColor { r: 0xF2, g: 0x7D, b: 0x8F };
const COLOR_DONE: RgbColor = RgbColor { r: 0x86, g: 0xE0, b: 0xA3 };

struct OpenMenuState {
    period: Period,
    inv: Arc<Inventory>,
    session_gen: u64,
    opening: bool,
}

struct CachedQuestState {
    uuid: Uuid,
    state: PlayerQuestState,
    state_rev: u64,
    dirty: bool,
    last_nxvar_sig: Option<(usize, usize, u32)>,
}

struct PluginCapsCache {
    nxskills: bool,
    economy: bool,
    checked_at_secs: u64,
}

struct PlacedBlockCache {
    next_seq: u64,
    entries: HashMap<BlockKey, u64>,
}

impl PlacedBlockCache {
    fn new() -> Self {
        Self {
            next_seq: 1,
            entries: HashMap::new(),
        }
    }

    fn record(&mut self, key: BlockKey) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        self.entries.insert(key, seq);
        if self.entries.len() >= MAX_PLACED_BLOCKS + PLACED_BLOCK_EVICT_HEADROOM {
            self.evict_oldest();
        }
    }

    fn take(&mut self, key: &BlockKey) -> bool {
        self.entries.remove(key).is_some()
    }

    fn shift_many(&mut self, world_id: &str, positions: &[world::BlockPos], delta: (i32, i32, i32)) {
        let mut to_insert = Vec::new();
        for pos in positions {
            let old_key = (world_id.to_string(), pos.x, pos.y, pos.z);
            if let Some(seq) = self.entries.remove(&old_key) {
                let new_key = (
                    world_id.to_string(),
                    pos.x.saturating_add(delta.0),
                    pos.y.saturating_add(delta.1),
                    pos.z.saturating_add(delta.2),
                );
                to_insert.push((new_key, seq));
            }
        }
        for (new_key, seq) in to_insert {
            self.entries.insert(new_key, seq);
        }
    }

    fn evict_oldest(&mut self) {
        if self.entries.len() <= MAX_PLACED_BLOCKS {
            return;
        }
        let mut seqs: Vec<u64> = self.entries.values().copied().collect();
        let drop_count = seqs.len().saturating_sub(MAX_PLACED_BLOCKS);
        let (_, &mut cutoff, _) = seqs.select_nth_unstable(drop_count);
        self.entries.retain(|_, &mut seq| seq >= cutoff);
    }
}

struct ClaimGuard(UuidKey);

impl ClaimGuard {
    fn try_acquire(key: UuidKey) -> Option<Self> {
        let mut set = IN_FLIGHT_CLAIM.lock().ok()?;
        if set.insert(key) {
            Some(Self(key))
        } else {
            None
        }
    }
}

impl Drop for ClaimGuard {
    fn drop(&mut self) {
        if let Ok(mut set) = IN_FLIGHT_CLAIM.lock() {
            set.remove(&self.0);
        }
    }
}

enum ClaimMode {
    All,
    Single(Period, usize),
}

static CONFIG: LazyLock<Mutex<Arc<PluginConfig>>> =
    LazyLock::new(|| Mutex::new(Arc::new(PluginConfig::default())));
static DATA_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));
static QUEST_CACHE: LazyLock<Mutex<HashMap<UuidKey, CachedQuestState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static IN_FLIGHT_CLAIM: LazyLock<Mutex<HashSet<UuidKey>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
static OPEN_MENUS: LazyLock<Mutex<HashMap<UuidKey, OpenMenuState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_MENU_GEN: AtomicU64 = AtomicU64::new(1);
static PLACED_BLOCKS: LazyLock<Mutex<PlacedBlockCache>> =
    LazyLock::new(|| Mutex::new(PlacedBlockCache::new()));
static RECENT_HITS: LazyLock<Mutex<HashMap<HitKey, (Uuid, u64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PLUGIN_CAPS: LazyLock<Mutex<PluginCapsCache>> = LazyLock::new(|| {
    Mutex::new(PluginCapsCache {
        nxskills: false,
        economy: false,
        checked_at_secs: 0,
    })
});
static VARS_REGISTERED: AtomicBool = AtomicBool::new(false);
static FLUSH_TASK_ID: AtomicU32 = AtomicU32::new(0);

fn get_plugin_caps(server_ref: &Server) -> (bool, bool) {
    let now = now_unix_secs();
    if let Ok(cache) = PLUGIN_CAPS.lock()
        && cache.checked_at_secs > 0
        && now.saturating_sub(cache.checked_at_secs) < PLUGIN_CAPS_TTL_SECS
    {
        return (cache.nxskills, cache.economy);
    }
    let mut nxskills = false;
    let mut economy = false;
    for perm in server_ref.get_all_permissions() {
        if perm.node.starts_with("nxskills:") {
            nxskills = true;
        } else if perm.node == "nxessentials:command.eco" || perm.node == "nxessentials:eco" {
            economy = true;
        }
        if nxskills && economy {
            break;
        }
    }
    if let Ok(mut cache) = PLUGIN_CAPS.lock() {
        cache.nxskills = nxskills;
        cache.economy = economy;
        cache.checked_at_secs = now.max(1);
    }
    (nxskills, economy)
}

fn invalidate_plugin_caps() {
    if let Ok(mut cache) = PLUGIN_CAPS.lock() {
        cache.checked_at_secs = 0;
    }
}

fn is_valid_mc_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 16
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn sanitize_ipc_field(raw: &str) -> String {
    raw.chars()
        .filter(|&c| !matches!(c, '\t' | '\r' | '\n' | '=') && !c.is_control())
        .collect()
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

fn current_config() -> Option<Arc<PluginConfig>> {
    match CONFIG.lock() {
        Ok(guard) => Some(Arc::clone(&guard)),
        Err(_) => {
            error!("NXQuests CONFIG mutex is poisoned; refusing to fall back to default config.");
            None
        }
    }
}

fn current_data_dir() -> Option<PathBuf> {
    DATA_DIR.lock().ok()?.clone()
}

fn rgb_text(text: &str, color: RgbColor) -> TextComponent {
    TextComponent::text(text).color_rgb(color).bold(false).italic(false)
}

fn styled_text(raw: &str, default_color: RgbColor) -> TextComponent {
    let base = crate::richtext::HexRgb {
        r: default_color.r,
        g: default_color.g,
        b: default_color.b,
    };
    let spans = crate::richtext::parse_styled_spans(raw, base);
    let mut root = TextComponent::text("").bold(false).italic(false);
    for span in spans {
        root = root.add_child(
            TextComponent::text(&span.text)
                .color_rgb(RgbColor {
                    r: span.color.r,
                    g: span.color.g,
                    b: span.color.b,
                })
                .bold(span.bold)
                .italic(span.italic),
        );
    }
    root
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

fn nxvar_sig(state: &PlayerQuestState) -> (usize, usize, u32) {
    let (d_done, w_done) = state.done_counts();
    (d_done, w_done, state.total_done)
}

async fn ensure_quest_state(player: &Player, now_secs: u64) -> Option<PlayerQuestState> {
    let uuid = player.get_id();
    let key = uuid_key(uuid);
    if let Ok(mut cache) = QUEST_CACHE.lock()
        && let Some(entry) = cache.get_mut(&key)
    {
        if entry.state.sync_period(now_secs) {
            entry.state_rev = entry.state_rev.wrapping_add(1);
            entry.dirty = true;
        }
        return Some(entry.state.clone());
    }
    let loaded = load_quests(player, now_secs).await;
    let Ok(mut cache) = QUEST_CACHE.lock() else {
        error!("NXQuests QUEST_CACHE mutex is poisoned.");
        return None;
    };
    let entry = cache.entry(key).or_insert_with(|| CachedQuestState {
        uuid,
        state: loaded,
        state_rev: 1,
        dirty: false,
        last_nxvar_sig: None,
    });
    if entry.state.sync_period(now_secs) {
        entry.state_rev = entry.state_rev.wrapping_add(1);
        entry.dirty = true;
    }
    Some(entry.state.clone())
}

async fn persist_cached_state(player: &Player, key: &UuidKey, only_if_dirty: bool) {
    let snap = {
        let Ok(cache) = QUEST_CACHE.lock() else {
            return;
        };
        let Some(entry) = cache.get(key) else {
            return;
        };
        if only_if_dirty && !entry.dirty {
            return;
        }
        (entry.state.clone(), entry.state_rev)
    };
    save_quests(player, &snap.0).await;
    if let Ok(mut cache) = QUEST_CACHE.lock()
        && let Some(entry) = cache.get_mut(key)
        && entry.state_rev == snap.1
    {
        entry.dirty = false;
    }
}

async fn flush_all_dirty_players(server_ref: &Server, evict_all: bool) {
    let dirty_list: Vec<(UuidKey, Uuid, PlayerQuestState, u64)> = {
        let Ok(cache) = QUEST_CACHE.lock() else {
            return;
        };
        cache
            .iter()
            .filter(|(_, entry)| entry.dirty)
            .map(|(&key, entry)| (key, entry.uuid, entry.state.clone(), entry.state_rev))
            .collect()
    };
    for (key, uuid, state, rev) in dirty_list {
        if let Some(player) = server_ref.get_player_by_uuid(uuid) {
            save_quests(&player, &state).await;
            if let Ok(mut cache) = QUEST_CACHE.lock()
                && let Some(entry) = cache.get_mut(&key)
                && entry.state_rev == rev
            {
                entry.dirty = false;
            }
        }
    }
    if evict_all && let Ok(mut cache) = QUEST_CACHE.lock() {
        cache.clear();
    }
}

async fn open_menu(
    player: &Player,
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    nxskills_active: bool,
    economy_active: bool,
) {
    let player_id = player.get_id();
    let key = uuid_key(player_id);
    // Close any prior container before registering the new menu generation.
    player.close_inventory().await;
    let (gui, inv) =
        create_quest_gui(state, cfg, period, now_unix_secs(), nxskills_active, economy_active)
            .await;
    let session_gen = NEXT_MENU_GEN.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut menus) = OPEN_MENUS.lock() {
        menus.insert(
            key,
            OpenMenuState {
                period,
                inv: Arc::new(inv),
                session_gen,
                opening: true,
            },
        );
    }
    player.open_gui(gui).await;
    scheduler::schedule_delayed_task(MENU_OPEN_GUARD_TICKS, move |_server| async move {
        if let Ok(mut menus) = OPEN_MENUS.lock()
            && let Some(menu) = menus.get_mut(&key)
            && menu.session_gen == session_gen
        {
            menu.opening = false;
        }
    });
}

async fn refresh_menu(
    player: &Player,
    state: &PlayerQuestState,
    cfg: &PluginConfig,
    period: Period,
    nxskills_active: bool,
    economy_active: bool,
) {
    let key = uuid_key(player.get_id());
    let inv = {
        let Ok(mut menus) = OPEN_MENUS.lock() else {
            return;
        };
        let Some(menu) = menus.get_mut(&key) else {
            drop(menus);
            open_menu(player, state, cfg, period, nxskills_active, economy_active).await;
            return;
        };
        menu.period = period;
        Arc::clone(&menu.inv)
    };
    let slots =
        build_quest_slots(state, cfg, period, now_unix_secs(), nxskills_active, economy_active)
            .await;
    inv.set_all_items(slots).await;
    player.get_inventory().sync();
}

fn ipc_reply_requests_reregister(reply: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(reply).to_ascii_lowercase();
    lower.contains("not registered")
        || lower.contains("unregistered")
        || lower.contains("unknown plugin")
        || lower.contains("unknown namespace")
        || lower.starts_with("err")
}

async fn push_nxvar_quests(player_id: Uuid, player_name: &str, state: &PlayerQuestState) {
    if !VARS_REGISTERED.load(Ordering::Relaxed) {
        let reg = b"nxvar:register\tnxquests\tdaily_done,daily_total,weekly_done,weekly_total,total_done\tNXQuests daily and weekly progress".to_vec();
        if let Ok(Ok(reply)) =
            pumpkin_plugin_api::host::ipc::send_ipc_message("nxcore".to_string(), reg).await
            && !ipc_reply_requests_reregister(&reply)
        {
            VARS_REGISTERED.store(true, Ordering::Relaxed);
        } else {
            return;
        }
    }
    let (d_done, w_done) = state.done_counts();
    let uid = format!("{:016x}{:016x}", player_id.high, player_id.low);
    let safe_name = sanitize_ipc_field(player_name);
    let payload = format!(
        "nxvar:set_player\t{uid}\t{safe_name}\tnxquests\tdaily_done={d_done}\tdaily_total={QUESTS_PER_PERIOD}\tweekly_done={w_done}\tweekly_total={QUESTS_PER_PERIOD}\ttotal_done={}",
        state.total_done
    )
    .into_bytes();
    match pumpkin_plugin_api::host::ipc::send_ipc_message("nxcore".to_string(), payload).await {
        Ok(Ok(reply)) => {
            if ipc_reply_requests_reregister(&reply) {
                VARS_REGISTERED.store(false, Ordering::Relaxed);
                debug!("NXCore requested re-registration for nxquests vars.");
            }
        }
        Ok(Err(err)) => {
            VARS_REGISTERED.store(false, Ordering::Relaxed);
            debug!("NXCore IPC error while pushing nxquests vars: {err}");
        }
        Err(()) => {
            VARS_REGISTERED.store(false, Ordering::Relaxed);
        }
    }
}

async fn push_nxvar_if_needed(
    key: &UuidKey,
    player_id: Uuid,
    player_name: &str,
    state: &PlayerQuestState,
    force: bool,
) {
    let sig = nxvar_sig(state);
    let should_push = {
        let Ok(mut cache) = QUEST_CACHE.lock() else {
            return;
        };
        if let Some(entry) = cache.get_mut(key) {
            if !force && entry.last_nxvar_sig == Some(sig) {
                false
            } else {
                entry.last_nxvar_sig = Some(sig);
                true
            }
        } else {
            force
        }
    };
    if should_push {
        push_nxvar_quests(player_id, player_name, state).await;
    }
}

async fn grant_quest_reward(
    server_ref: &Server,
    player: &Player,
    cfg: &PluginConfig,
    q: &QuestTemplate,
) -> (u64, u32) {
    let (r_item, r_count) = scaled_reward_item(q, cfg);
    if r_count > 0 {
        let item = ItemStack::of(r_item, r_count);
        player.get_inventory().give_item(item, true).await;
    }

    let player_id = player.get_id();
    let player_name = player.get_name();
    let valid_name = is_valid_mc_name(&player_name);
    let mut granted_xp = 0u64;
    let mut granted_pts = 0u32;
    let (nxskills_loaded, economy_loaded) = get_plugin_caps(server_ref);

    if cfg.skillstree_integration {
        if !valid_name {
            warn!(
                "Skipping NXSkills console reward for quest {}: invalid player name.",
                q.id
            );
        } else if nxskills_loaded {
            let raw_xp = scaled_skill_xp(q, cfg);
            let xp = raw_xp.min(MAX_NXSKILLS_XP_CMD);
            if xp > 0 {
                if raw_xp > MAX_NXSKILLS_XP_CMD {
                    warn!(
                        "Quest {} XP reward ({raw_xp}) exceeded NXSkills limit; clamped to {xp}.",
                        q.id
                    );
                }
                if server_ref.get_player_by_uuid(player_id).is_some() {
                    let xp_cmd = format!("sk addxp {player_name} {xp} {}", q.branch_en);
                    // Pumpkin 0.3.0 execute_command returns unit, so guard prerequisites before dispatch.
                    server_ref
                        .execute_command(xp_cmd, server::CommandSender::Console)
                        .await;
                    granted_xp = xp;
                }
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
                if server_ref.get_player_by_uuid(player_id).is_some() {
                    let pts_cmd = format!("sk grant {player_name} {pts}");
                    server_ref
                        .execute_command(pts_cmd, server::CommandSender::Console)
                        .await;
                    granted_pts = pts;
                }
            }
        } else {
            warn!(
                "Skipping NXSkills reward for quest {}: nxskills plugin is not loaded.",
                q.id
            );
        }
    }

    if cfg.nxessentials_economy && economy_loaded {
        if !valid_name {
            warn!(
                "Skipping economy console reward for quest {}: invalid player name.",
                q.id
            );
        } else {
            let money = cfg.effective_money(q.id, q.period == Period::Daily);
            if money > 0 && server_ref.get_player_by_uuid(player_id).is_some() {
                let eco_cmd = format!("eco give {player_name} {money}");
                server_ref
                    .execute_command(eco_cmd, server::CommandSender::Console)
                    .await;
            }
        }
    }

    let title = tr(cfg.lang, q.title_en, q.title_id);
    debug!("{player_name} claimed quest {}", q.id);
    let msg = match cfg.lang {
        Lang::En => format!("Claimed quest: {title}!"),
        Lang::Id => format!("Misi diklaim: {title}!"),
    };
    player.send_system_message(rgb_text(&msg, COLOR_DONE), false);
    (granted_xp, granted_pts)
}

async fn execute_claim(
    server_ref: &Server,
    player: &Player,
    cfg: &PluginConfig,
    mode: ClaimMode,
) -> Option<(usize, PlayerQuestState)> {
    let player_id = player.get_id();
    let key = uuid_key(player_id);
    let _guard = ClaimGuard::try_acquire(key)?;
    let now = now_unix_secs();
    let _ = ensure_quest_state(player, now).await?;

    let (claimed_quests, claimed_snapshot, claimed_rev) = {
        let Ok(mut cache) = QUEST_CACHE.lock() else {
            return None;
        };
        let Some(entry) = cache.get_mut(&key) else {
            return None;
        };
        let mut claimed = Vec::new();
        match mode {
            ClaimMode::All => {
                for period in [Period::Daily, Period::Weekly] {
                    for i in 0..QUESTS_PER_PERIOD {
                        if let Some(q) = entry
                            .state
                            .try_claim_with(period, i, |qt| target_of(qt, cfg))
                        {
                            claimed.push(q);
                        }
                    }
                }
            }
            ClaimMode::Single(period, idx) => {
                if let Some(q) = entry
                    .state
                    .try_claim_with(period, idx, |qt| target_of(qt, cfg))
                {
                    claimed.push(q);
                }
            }
        }
        if claimed.is_empty() {
            return Some((0, entry.state.clone()));
        }
        entry.state_rev = entry.state_rev.wrapping_add(1);
        entry.dirty = true;
        (claimed, entry.state.clone(), entry.state_rev)
    };

    // Persist claimed = true before granting any rewards so crashes or re-entry cannot double-claim.
    save_quests(player, &claimed_snapshot).await;
    if let Ok(mut cache) = QUEST_CACHE.lock()
        && let Some(entry) = cache.get_mut(&key)
        && entry.state_rev == claimed_rev
    {
        entry.dirty = false;
    }

    let mut total_xp = 0u64;
    let mut total_pts = 0u32;
    for q in &claimed_quests {
        let (xp, pts) = grant_quest_reward(server_ref, player, cfg, q).await;
        total_xp = total_xp.saturating_add(xp);
        total_pts = total_pts.saturating_add(pts);
    }

    let final_state = {
        let Ok(mut cache) = QUEST_CACHE.lock() else {
            return Some((claimed_quests.len(), claimed_snapshot));
        };
        if let Some(entry) = cache.get_mut(&key) {
            if total_xp > 0 || total_pts > 0 {
                entry.state.total_sk_xp = entry.state.total_sk_xp.saturating_add(total_xp);
                entry.state.total_sk_pts = entry.state.total_sk_pts.saturating_add(total_pts);
                entry.state_rev = entry.state_rev.wrapping_add(1);
                entry.dirty = true;
            }
            entry.state.clone()
        } else {
            claimed_snapshot
        }
    };

    if total_xp > 0 || total_pts > 0 {
        persist_cached_state(player, &key, true).await;
    }
    push_nxvar_if_needed(&key, player_id, &player.get_name(), &final_state, true).await;

    let count = claimed_quests.len();
    play_sound_preset(
        player,
        cfg.quest_claim_sound,
        0.85,
        if count > 1 { 1.0 } else { 1.1 },
    );
    if cfg.quest_claim_particles {
        let pos = player.get_position();
        player.spawn_particles(
            Particle::HappyVillager,
            (pos.0, pos.1 + 1.0, pos.2),
            if count > 1 { 12 } else { 10 },
            (0.45, 0.5, 0.45),
            0.05,
        );
    }

    if server_ref.get_player_by_uuid(player_id).is_none()
        && let Ok(mut cache) = QUEST_CACHE.lock()
    {
        cache.remove(&key);
    }

    Some((count, final_state))
}

async fn advance_quest(player: &Player, objective: QuestObjective, amount: u32) {
    let Some(cfg) = current_config() else {
        return;
    };
    let now = now_unix_secs();
    let player_id = player.get_id();
    let key = uuid_key(player_id);
    let _ = ensure_quest_state(player, now).await;

    let (completed, state_snapshot, should_push_nxvar) = {
        let Ok(mut cache) = QUEST_CACHE.lock() else {
            return;
        };
        let Some(entry) = cache.get_mut(&key) else {
            return;
        };
        let (changed, completed) =
            entry
                .state
                .record_progress_with(now, objective, amount, |qt| target_of(qt, &cfg));
        if !changed {
            return;
        }
        entry.state_rev = entry.state_rev.wrapping_add(1);
        entry.dirty = true;
        let sig = nxvar_sig(&entry.state);
        let push = !completed.is_empty() || entry.last_nxvar_sig != Some(sig);
        if push {
            entry.last_nxvar_sig = Some(sig);
        }
        (completed, entry.state.clone(), push)
    };

    if should_push_nxvar {
        push_nxvar_quests(player_id, &player.get_name(), &state_snapshot).await;
    }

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
                player.show_subtitle(rgb_text(
                    &match cfg.lang {
                        Lang::En => format!("{title}  |  /quest"),
                        Lang::Id => format!("{title}  |  /quest"),
                    },
                    COLOR_CREAM,
                ));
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

fn record_hit(world_id: String, entity_id: i64, attacker: Uuid) {
    let now = now_unix_secs();
    let Ok(mut hits) = RECENT_HITS.lock() else {
        return;
    };
    hits.retain(|_, (_, ts)| now.saturating_sub(*ts) <= HIT_TTL_SECS);
    let key = (world_id, entity_id);
    if hits.len() >= MAX_TRACKED_HITS && !hits.contains_key(&key)
        && let Some(oldest_key) = hits
            .iter()
            .min_by_key(|(_, (_, ts))| *ts)
            .map(|(k, _)| k.clone())
    {
        hits.remove(&oldest_key);
    }
    hits.insert(key, (attacker, now));
}

fn take_hit(server_ref: &Server, entity_id: i64) -> Option<Uuid> {
    let now = now_unix_secs();
    let candidates: Vec<(HitKey, Uuid, u64)> = {
        let mut hits = RECENT_HITS.lock().ok()?;
        hits.retain(|_, (_, ts)| now.saturating_sub(*ts) <= HIT_TTL_SECS);
        hits.iter()
            .filter(|((_, eid), _)| *eid == entity_id)
            .map(|(k, &(uid, ts))| (k.clone(), uid, ts))
            .collect()
    };
    if candidates.is_empty() {
        return None;
    }
    let chosen = if candidates.len() == 1 {
        candidates[0].clone()
    } else {
        let raw_id = i32::try_from(entity_id).ok();
        candidates
            .iter()
            .find(|((wname, _), _, _)| {
                raw_id.is_some_and(|id| {
                    server_ref
                        .get_world_by_name(wname)
                        .is_some_and(|w| w.get_entity_by_id(id).is_some())
                })
            })
            .or_else(|| candidates.iter().max_by_key(|(_, _, ts)| *ts))
            .cloned()?
    };
    if let Ok(mut hits) = RECENT_HITS.lock() {
        hits.remove(&chosen.0);
    }
    Some(chosen.1)
}

fn direction_delta(dir: &str) -> Option<(i32, i32, i32)> {
    match dir.to_ascii_lowercase().as_str() {
        "north" => Some((0, 0, -1)),
        "south" => Some((0, 0, 1)),
        "west" => Some((-1, 0, 0)),
        "east" => Some((1, 0, 0)),
        "up" => Some((0, 1, 0)),
        "down" => Some((0, -1, 0)),
        _ => None,
    }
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
        require_perm(&sender, PERM_MENU).await?;
        let Some(cfg) = current_config() else {
            return Err(CommandError::CommandFailed(rgb_text(
                "NXQuests configuration state is unavailable.",
                COLOR_WARN,
            )));
        };
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Only players can open /quest.",
                    "Perintah /quest hanya untuk pemain.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let Some(state) = ensure_quest_state(&player, now_unix_secs()).await else {
            return Ok(0);
        };
        let (nx_loaded, eco_loaded) = get_plugin_caps(&server_ref);
        let nxskills_active = cfg.skillstree_integration && nx_loaded;
        let economy_active = cfg.nxessentials_economy && eco_loaded;
        open_menu(&player, &state, &cfg, self.period, nxskills_active, economy_active).await;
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
        require_perm(&sender, PERM_CLAIM).await?;
        let Some(cfg) = current_config() else {
            return Err(CommandError::CommandFailed(rgb_text(
                "NXQuests configuration state is unavailable.",
                COLOR_WARN,
            )));
        };
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Only players can use /quest claim.",
                    "Perintah ini hanya untuk pemain.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let Some((count, _)) = execute_claim(&server_ref, &player, &cfg, ClaimMode::All).await
        else {
            sender.send_message(rgb_text(
                tr(
                    cfg.lang,
                    "A claim is already in progress. Please wait.",
                    "Klaim sedang diproses. Mohon tunggu sebentar.",
                ),
                COLOR_MUTED,
            ));
            return Ok(0);
        };
        if count == 0 {
            sender.send_message(rgb_text(
                tr(
                    cfg.lang,
                    "No completed quests ready to claim.",
                    "Belum ada misi yang siap diklaim.",
                ),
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
        require_perm(&sender, PERM_INFO).await?;
        let Some(cfg) = current_config() else {
            return Err(CommandError::CommandFailed(rgb_text(
                "NXQuests configuration state is unavailable.",
                COLOR_WARN,
            )));
        };
        let Some(player) = sender.as_player() else {
            sender.send_error(rgb_text(
                tr(
                    cfg.lang,
                    "Only players can use /quest info.",
                    "Perintah ini hanya untuk pemain.",
                ),
                COLOR_WARN,
            ));
            return Ok(0);
        };
        let now = now_unix_secs();
        let Some(state) = ensure_quest_state(&player, now).await else {
            return Ok(0);
        };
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
        require_perm(&sender, PERM_HELP).await?;
        let lang = current_config().map(|c| c.lang).unwrap_or(Lang::En);
        sender.send_message(
            styled_text(
                &format!("NXQuests v{PLUGIN_VERSION}"),
                COLOR_ACCENT,
            )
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
        require_perm(&sender, PERM_HELP).await?;
        let lang = current_config().map(|c| c.lang).unwrap_or(Lang::En);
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
        if sender.is_console()
            || sender.has_permission(PERM_RELOAD.to_string()).await
            || sender.has_permission(PERM_REROLL.to_string()).await
        {
            sender.send_message(rgb_text(
                "/nxquests reload | /nxquests reroll <player>",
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
        if !sender.is_console() && !sender.has_permission(PERM_RELOAD.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let lang = current_config().map(|c| c.lang).unwrap_or(Lang::En);
        let Some(dir) = current_data_dir() else {
            return Err(CommandError::CommandFailed(rgb_text(
                tr(
                    lang,
                    "Plugin data folder is not available.",
                    "Folder data plugin belum tersedia.",
                ),
                COLOR_WARN,
            )));
        };
        match load_or_create_config(&dir) {
            Ok(cfg) => {
                let new_lang = cfg.lang;
                invalidate_plugin_caps();
                VARS_REGISTERED.store(false, Ordering::Relaxed);
                let Ok(mut slot) = CONFIG.lock() else {
                    return Err(CommandError::CommandFailed(rgb_text(
                        "NXQuests configuration lock is poisoned.",
                        COLOR_WARN,
                    )));
                };
                *slot = Arc::new(cfg);
                sender.send_message(rgb_text(
                    tr(
                        new_lang,
                        "NXQuests config.toml reloaded.",
                        "config.toml NXQuests dimuat ulang.",
                    ),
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
        if !sender.is_console() && !sender.has_permission(PERM_REROLL.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }
        let Some(cfg) = current_config() else {
            return Err(CommandError::CommandFailed(rgb_text(
                "NXQuests configuration state is unavailable.",
                COLOR_WARN,
            )));
        };
        let lang = cfg.lang;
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
        let target_id = target.get_id();
        let target_key = uuid_key(target_id);
        let now = now_unix_secs();
        let _ = ensure_quest_state(&target, now).await;
        let new_state = {
            let Ok(mut cache) = QUEST_CACHE.lock() else {
                return Ok(0);
            };
            let Some(entry) = cache.get_mut(&target_key) else {
                return Ok(0);
            };
            entry.state.reroll(now);
            entry.state_rev = entry.state_rev.wrapping_add(1);
            entry.dirty = true;
            entry.state.clone()
        };
        persist_cached_state(&target, &target_key, false).await;
        push_nxvar_if_needed(&target_key, target_id, &target.get_name(), &new_state, true).await;

        // Refresh open GUI if the player is currently viewing /quest.
        let open_period = OPEN_MENUS
            .lock()
            .ok()
            .and_then(|menus| menus.get(&target_key).map(|m| m.period));
        if let Some(period) = open_period {
            let (nx_loaded, eco_loaded) = get_plugin_caps(&server_ref);
            let nxskills_active = cfg.skillstree_integration && nx_loaded;
            let economy_active = cfg.nxessentials_economy && eco_loaded;
            refresh_menu(
                &target,
                &new_state,
                &cfg,
                period,
                nxskills_active,
                economy_active,
            )
            .await;
        }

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
        let Some(state) = ensure_quest_state(&ev.player, now).await else {
            return;
        };
        let key = uuid_key(ev.player.get_id());
        persist_cached_state(&ev.player, &key, true).await;
        push_nxvar_if_needed(&key, ev.player.get_id(), &ev.player.get_name(), &state, true).await;
        let Some(cfg) = current_config() else {
            return;
        };
        if !cfg.join_ready_reminder {
            return;
        }
        let ready = state.ready_count_with(|qt| target_of(qt, &cfg));
        if ready > 0 {
            let msg = match cfg.lang {
                Lang::En => format!("You have {ready} quest reward(s) ready. Open /quest."),
                Lang::Id => format!("Ada {ready} hadiah misi siap diklaim. Buka /quest."),
            };
            ev.player
                .send_system_message(rgb_text(&msg, COLOR_ACCENT), false);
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
        persist_cached_state(&ev.player, &key, true).await;
        let claim_active = IN_FLIGHT_CLAIM
            .lock()
            .ok()
            .is_some_and(|set| set.contains(&key));
        if !claim_active && let Ok(mut cache) = QUEST_CACHE.lock() {
            cache.remove(&key);
        }
    }
}

struct InventoryCloseHandler;

impl EventHandler<InventoryCloseEvent> for InventoryCloseHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let key = uuid_key(ev.player.get_id());
        if let Ok(mut menus) = OPEN_MENUS.lock()
            && let Some(menu) = menus.get(&key)
        {
            if menu.opening {
                return;
            }
            if ev.window_type.is_some() && ev.window_type != Some(Screen::Generic9x6) {
                return;
            }
            menus.remove(&key);
        }
        clear_pending_consume(&key);
    }
}

struct InventoryDragHandler;

impl EventHandler<InventoryDragEvent> for InventoryDragHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryDragEvent>) {
        let Ok(ev) = event.get() else { return };
        clear_pending_consume(&uuid_key(ev.player.get_id()));
    }
}

struct InteractEntityHandler;

impl EventHandler<PlayerInteractEntityEvent> for InteractEntityHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEntityEvent>) {
        let Ok(ev) = event.get() else { return };
        clear_pending_consume(&uuid_key(ev.player.get_id()));
    }
}

struct PlayerDeathHandler;

impl EventHandler<PlayerDeathEvent> for PlayerDeathHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        clear_pending_consume(&uuid_key(ev.player.get_id()));
    }
}

struct InventoryClickHandler;

impl EventHandler<InventoryClickEvent> for InventoryClickHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let player_id = ev.player.get_id();
        let key = uuid_key(player_id);
        clear_pending_consume(&key);

        let (period, session_gen) = {
            let Ok(menus) = OPEN_MENUS.lock() else { return };
            let Some(menu) = menus.get(&key) else { return };
            (menu.period, menu.session_gen)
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
            if let Ok(mut menus) = OPEN_MENUS.lock()
                && menus.get(&key).is_some_and(|m| m.session_gen == session_gen)
            {
                menus.remove(&key);
            }
            player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.5, 1.0);
            player.close_inventory().await;
            return;
        }

        let Some(cfg) = current_config() else {
            return;
        };
        let (nx_loaded, eco_loaded) = get_plugin_caps(&server_ref);
        let nxskills_active = cfg.skillstree_integration && nx_loaded;
        let economy_active = cfg.nxessentials_economy && eco_loaded;

        if slot == SLOT_TAB_DAILY {
            if period != Period::Daily
                && let Some(state) = ensure_quest_state(&player, now_unix_secs()).await
            {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.1);
                refresh_menu(&player, &state, &cfg, Period::Daily, nxskills_active, economy_active)
                    .await;
            }
            return;
        }
        if slot == SLOT_TAB_WEEKLY {
            if period != Period::Weekly
                && let Some(state) = ensure_quest_state(&player, now_unix_secs()).await
            {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.55, 1.1);
                refresh_menu(&player, &state, &cfg, Period::Weekly, nxskills_active, economy_active)
                    .await;
            }
            return;
        }
        if slot == SLOT_CLAIM_ALL {
            let Some((claimed, state)) =
                execute_claim(&server_ref, &player, &cfg, ClaimMode::All).await
            else {
                return;
            };
            if claimed == 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.6, 1.0);
            } else {
                refresh_menu(&player, &state, &cfg, period, nxskills_active, economy_active).await;
            }
            return;
        }

        if let Some(q_idx) = QUEST_SLOTS.iter().position(|&s| s == slot) {
            let Some((claimed, state)) =
                execute_claim(&server_ref, &player, &cfg, ClaimMode::Single(period, q_idx)).await
            else {
                return;
            };
            if claimed == 0 {
                player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.55, 1.0);
            } else {
                refresh_menu(&player, &state, &cfg, period, nxskills_active, economy_active).await;
            }
        }
    }
}

struct BlockPlaceHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(cfg) = current_config() else {
            return;
        };
        if ev.cancelled || !cfg.anti_exploit_placed_blocks {
            return;
        }
        // Only track block types that can advance a quest objective.
        if classify_block(&ev.block_placed).is_none() {
            return;
        }
        // BlockPlaceEvent does not expose target_world in Pumpkin 0.3.0 WIT.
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
        let block_key = (
            ev.target_world.get_id(),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        let Some(player) = ev.player else {
            if let Ok(mut c) = PLACED_BLOCKS.lock() {
                c.take(&block_key);
            }
            return;
        };
        let Some(cfg) = current_config() else {
            return;
        };
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            if let Ok(mut c) = PLACED_BLOCKS.lock() {
                c.take(&block_key);
            }
            return;
        }
        let placed = PLACED_BLOCKS
            .lock()
            .ok()
            .is_some_and(|mut c| c.take(&block_key));
        if cfg.anti_exploit_placed_blocks && placed {
            return;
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

struct BlockDestroyHandler;

impl EventHandler<BlockDestroyEvent> for BlockDestroyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockDestroyEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let key = (
            ev.target_world.get_id(),
            ev.block_pos.x,
            ev.block_pos.y,
            ev.block_pos.z,
        );
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.take(&key);
        }
    }
}

struct EntityExplodeHandler;

impl EventHandler<EntityExplodeEvent> for EntityExplodeHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityExplodeEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let world_id = ev.target_world.get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            for pos in ev.affected_blocks {
                cache.take(&(world_id.clone(), pos.x, pos.y, pos.z));
            }
        }
    }
}

struct PistonExtendHandler;

impl EventHandler<BlockPistonExtendEvent> for PistonExtendHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonExtendEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let Some(delta) = direction_delta(&ev.direction) else {
            return;
        };
        let world_id = ev.target_world.get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.shift_many(&world_id, &ev.blocks, delta);
        }
    }
}

struct PistonRetractHandler;

impl EventHandler<BlockPistonRetractEvent> for PistonRetractHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPistonRetractEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let Some(delta) = direction_delta(&ev.direction) else {
            return;
        };
        let world_id = ev.target_world.get_id();
        if let Ok(mut cache) = PLACED_BLOCKS.lock() {
            cache.shift_many(&world_id, &ev.blocks, delta);
        }
    }
}

struct HarvestHandler;

impl EventHandler<PlayerHarvestBlockEvent> for HarvestHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerHarvestBlockEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(cfg) = current_config() else {
            return;
        };
        if ev.cancelled || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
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
        let Some(cfg) = current_config() else {
            return;
        };
        if ev.cancelled
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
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
    let selected = usize::from(inv.get_selected_slot());
    let storage = inv.get_storage_contents();

    // Check held slots first to minimize host round-trips in common cases.
    if let Some(Some(item)) = storage.get(selected)
        && normalize_item_key_eq(&item.get_registry_key().await, target_key)
    {
        total = total.saturating_add(u32::from(item.get_count().await));
    }
    if let Some(item) = inv.get_off_hand()
        && normalize_item_key_eq(&item.get_registry_key().await, target_key)
    {
        total = total.saturating_add(u32::from(item.get_count().await));
    }
    for (idx, slot) in storage.into_iter().enumerate() {
        if idx == selected {
            continue;
        }
        if let Some(item) = slot
            && normalize_item_key_eq(&item.get_registry_key().await, target_key)
        {
            total = total.saturating_add(u32::from(item.get_count().await));
        }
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
        let Some(cfg) = current_config() else {
            clear_pending_consume(&key);
            return;
        };
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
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
        let Some(cfg) = current_config() else {
            return;
        };
        if ev.cancelled || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
        {
            return;
        }
        let item_key = normalize_item_key(&ev.item_name);
        if item_key.is_empty() || !is_edible_food_key(&item_key) {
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
        let Some(cfg) = current_config() else {
            return;
        };
        if ev.amount <= 0
            || (cfg.disable_in_creative && ev.player.get_gamemode() == GameMode::Creative)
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
        if ev.cancelled || ev.damage <= 0.0 {
            return;
        }
        // Check target is a hostile mob before scanning online players.
        let is_hostile = ev
            .target_world
            .get_entity_by_id(ev.entity_id)
            .is_some_and(|e| is_hostile_mob(e.get_type()));
        if !is_hostile {
            return;
        }
        let damager_id = i64::from(ev.damager_id);
        let attacker = if let Some(shooter) = ev.shooter_uuid {
            server_ref.get_player_by_uuid(shooter)
        } else {
            server_ref
                .get_all_players()
                .into_iter()
                .find(|p| i64::from(p.as_entity().get_id()) == damager_id)
        };
        if let Some(player) = attacker {
            record_hit(
                ev.target_world.get_id(),
                i64::from(ev.entity_id),
                player.get_id(),
            );
        }
    }
}

struct DeathHandler;

impl EventHandler<EntityDeathEvent> for DeathHandler {
    async fn handle(&self, server_ref: Server, event: EventRef<'_, EntityDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        let Some(attacker_uuid) = take_hit(&server_ref, i64::from(ev.entity_id)) else {
            return;
        };
        let Some(player) = server_ref.get_player_by_uuid(attacker_uuid) else {
            return;
        };
        let Some(cfg) = current_config() else {
            return;
        };
        if cfg.disable_in_creative && player.get_gamemode() == GameMode::Creative {
            return;
        }
        advance_quest(&player, QuestObjective::KillMob, 1).await;
    }
}

struct QuestPlayerSuggest;
impl CommandSuggestionHandler for QuestPlayerSuggest {
    async fn suggest(
        &self,
        sender: CommandSender,
        server_ref: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let end = (request.cursor as usize).min(request.input.len());
        let start = (request.start as usize).min(end);
        if !sender.is_console() && !sender.has_permission(PERM_REROLL.to_string()).await {
            return CommandSuggestions {
                start: request.start,
                length: end.saturating_sub(start) as u32,
                values: Vec::new(),
            };
        }
        let typed = request
            .input
            .get(start..end)
            .unwrap_or(&request.remaining)
            .trim()
            .to_ascii_lowercase();
        let mut seen = HashSet::new();
        let mut values: Vec<String> = Vec::new();
        for p in server_ref.get_all_players() {
            let name = p.get_name();
            let lower = name.to_ascii_lowercase();
            if (typed.is_empty() || lower.starts_with(&typed)) && seen.insert(lower) {
                values.push(name);
            }
        }
        values.sort_by_key(|a| a.to_ascii_lowercase());
        values.truncate(64);
        CommandSuggestions {
            start: request.start,
            length: end.saturating_sub(start) as u32,
            values: values
                .into_iter()
                .map(|value| CommandSuggestion {
                    value,
                    tooltip: None,
                })
                .collect(),
        }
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
        // Fallback runtime check if the loader does not reject missing metadata dependencies.
        if !context
            .get_server()
            .get_all_permissions()
            .iter()
            .any(|p| p.node.starts_with("nxcore:"))
        {
            return Err(
                "NXQuests requires NXCore (nxcore.wasm). Place nxcore.wasm in plugins/ and restart the server."
                    .to_string(),
            );
        }
        let data_dir = PathBuf::from(context.get_data_folder());
        if let Ok(mut slot) = DATA_DIR.lock() {
            *slot = Some(data_dir.clone());
        }
        match load_or_create_config(&data_dir) {
            Ok(cfg) => {
                if let Ok(mut slot) = CONFIG.lock() {
                    *slot = Arc::new(cfg);
                }
            }
            Err(err) => {
                return Err(format!(
                    "Failed to load NXQuests config.toml (path: {}): {err}",
                    data_dir.display()
                ));
            }
        }

        for (node, description, default) in [
            (PERM_ROOT, "Access /nxquests root command", PermissionDefault::Allow),
            (PERM_MENU, "Use /quest, /quest daily, and /quest weekly", PermissionDefault::Allow),
            (PERM_CLAIM, "Use /quest claim", PermissionDefault::Allow),
            (PERM_INFO, "Use /quest info", PermissionDefault::Allow),
            (PERM_HELP, "Use /quest help and /quest version", PermissionDefault::Allow),
            (PERM_REROLL, "Use /quest reroll <player>", PermissionDefault::Op(PermissionLevel::Two)),
            (PERM_RELOAD, "Use /quest reload", PermissionDefault::Op(PermissionLevel::Two)),
        ] {
            context.register_permission(&Permission {
                node: node.to_string(),
                description: description.to_string(),
                default,
                children: Vec::new(),
            })?;
        }

        let names = vec![
            "nxquests".to_string(),
            "quest".to_string(),
            "quests".to_string(),
            "q".to_string(),
        ];
        let reroll_target =
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .suggest(QuestPlayerSuggest)
                .execute(QuestAdminRerollCmd);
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
            .then(CommandNode::literal("reload").execute(QuestAdminReloadCmd))
            .then(CommandNode::literal("reroll").then(reroll_target))
            .execute(QuestOpenCmd {
                period: Period::Daily,
            });
        context.register_command(cmd, PERM_ROOT.to_string()).await;

        context.register_event_handler::<PlayerJoinEvent, _>(JoinHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerLeaveEvent, _>(LeaveHandler, EventPriority::Normal, false);
        context.register_event_handler::<InventoryCloseEvent, _>(InventoryCloseHandler, EventPriority::Normal, false);
        context.register_event_handler::<InventoryClickEvent, _>(InventoryClickHandler, EventPriority::High, true);
        context.register_event_handler::<InventoryDragEvent, _>(InventoryDragHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerInteractEntityEvent, _>(InteractEntityHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerDeathEvent, _>(PlayerDeathHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockPlaceEvent, _>(BlockPlaceHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockBreakEvent, _>(BlockBreakHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockDestroyEvent, _>(BlockDestroyHandler, EventPriority::Normal, false);
        context.register_event_handler::<EntityExplodeEvent, _>(EntityExplodeHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockPistonExtendEvent, _>(PistonExtendHandler, EventPriority::Normal, false);
        context.register_event_handler::<BlockPistonRetractEvent, _>(PistonRetractHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerHarvestBlockEvent, _>(HarvestHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerFishEvent, _>(FishHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerDropItemEvent, _>(DropItemHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerItemConsumeEvent, _>(ConsumeHandler, EventPriority::Normal, false);
        context.register_event_handler::<PlayerExpChangeEvent, _>(ExpChangeHandler, EventPriority::Normal, false);
        context.register_event_handler::<EntityDamageByEntityEvent, _>(DamageHandler, EventPriority::Normal, true);
        context.register_event_handler::<EntityDeathEvent, _>(DeathHandler, EventPriority::Normal, false);

        let task_id = scheduler::schedule_repeating_task(
            FLUSH_INTERVAL_TICKS,
            FLUSH_INTERVAL_TICKS,
            |server_ref| async move {
                flush_all_dirty_players(&server_ref, false).await;
            },
        );
        FLUSH_TASK_ID.store(task_id, Ordering::Relaxed);

        info!("NXQuests v{PLUGIN_VERSION} by {PLUGIN_AUTHOR} loaded (requires NXCore; Daily & Weekly quests). Run /nxquests help in-game.");
        Ok(())
    }

    async fn on_unload(&self, context: Context) -> Result<()> {
        let task_id = FLUSH_TASK_ID.swap(0, Ordering::Relaxed);
        if task_id != 0 {
            scheduler::cancel_task(task_id);
        }
        let server_ref = context.get_server();
        let open_keys: Vec<UuidKey> = OPEN_MENUS
            .lock()
            .ok()
            .map(|mut menus| menus.drain().map(|(k, _)| k).collect())
            .unwrap_or_default();
        for (high, low) in open_keys {
            if let Some(player) = server_ref.get_player_by_uuid(Uuid { high, low }) {
                player.close_inventory().await;
            }
        }
        flush_all_dirty_players(&server_ref, true).await;
        if let Ok(mut pending) = PENDING_CONSUMES.lock() {
            pending.clear();
        }
        Ok(())
    }
}

register_plugin!(NxQuestsPlugin);
