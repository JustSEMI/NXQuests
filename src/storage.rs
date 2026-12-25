use pumpkin_plugin_api::{PersistentDataHolder, Player};

use crate::quests::{
    PlayerQuestState, pack_bool_arr, pack_u32_arr, unpack_bool_arr, unpack_u32_arr,
};

const NAMESPACE: &str = "nxquests";
const LEGACY_NAMESPACE: &str = "questboard";
const KEY_DAY: &str = "day_id";
const KEY_WEEK: &str = "week_id";
const KEY_DAILY_OFF: &str = "daily_offset";
const KEY_WEEKLY_OFF: &str = "weekly_offset";
const KEY_DAILY_PROG: &str = "daily_prog";
const KEY_DAILY_CLAIMED: &str = "daily_claimed";
const KEY_WEEKLY_PROG: &str = "weekly_prog";
const KEY_WEEKLY_CLAIMED: &str = "weekly_claimed";
const KEY_TOTAL_DONE: &str = "total_done";
const KEY_TOTAL_SK_XP: &str = "total_sk_xp";
const KEY_TOTAL_SK_PTS: &str = "total_sk_pts";

pub async fn load_quests(player: &Player, now_secs: u64) -> PlayerQuestState {
    let mut state = PlayerQuestState::default();
    let ns_day = player.get_long(NAMESPACE, KEY_DAY).await;
    let ns_week = player.get_long(NAMESPACE, KEY_WEEK).await;
    // One-time fallback to legacy `questboard` namespace so existing saves survive rename.
    let (ns, day_val, week_val) = if ns_day.is_some() || ns_week.is_some() {
        (NAMESPACE, ns_day, ns_week)
    } else {
        let leg_day = player.get_long(LEGACY_NAMESPACE, KEY_DAY).await;
        let leg_week = player.get_long(LEGACY_NAMESPACE, KEY_WEEK).await;
        if leg_day.is_some() || leg_week.is_some() {
            (LEGACY_NAMESPACE, leg_day, leg_week)
        } else {
            (NAMESPACE, None, None)
        }
    };
    if let Some(v) = day_val {
        state.day_id = v.max(0) as u64;
    }
    if let Some(v) = week_val {
        state.week_id = v.max(0) as u64;
    }
    if let Some(v) = player.get_long(ns, KEY_DAILY_OFF).await {
        state.daily_offset = v.max(0) as u64;
    }
    if let Some(v) = player.get_long(ns, KEY_WEEKLY_OFF).await {
        state.weekly_offset = v.max(0) as u64;
    }
    if let Some(raw) = player.get_string(ns, KEY_DAILY_PROG).await {
        state.daily_prog = unpack_u32_arr(&raw);
    }
    if let Some(raw) = player.get_string(ns, KEY_DAILY_CLAIMED).await {
        state.daily_claimed = unpack_bool_arr(&raw);
    }
    if let Some(raw) = player.get_string(ns, KEY_WEEKLY_PROG).await {
        state.weekly_prog = unpack_u32_arr(&raw);
    }
    if let Some(raw) = player.get_string(ns, KEY_WEEKLY_CLAIMED).await {
        state.weekly_claimed = unpack_bool_arr(&raw);
    }
    if let Some(v) = player.get_int(ns, KEY_TOTAL_DONE).await {
        state.total_done = v.max(0) as u32;
    }
    if let Some(v) = player.get_long(ns, KEY_TOTAL_SK_XP).await {
        state.total_sk_xp = v.max(0) as u64;
    }
    if let Some(v) = player.get_int(ns, KEY_TOTAL_SK_PTS).await {
        state.total_sk_pts = v.max(0) as u32;
    }
    state.sync_period(now_secs);
    state
}

pub async fn save_quests(player: &Player, state: &PlayerQuestState) {
    player
        .set_long(NAMESPACE, KEY_DAY, state.day_id.min(i64::MAX as u64) as i64)
        .await;
    player
        .set_long(NAMESPACE, KEY_WEEK, state.week_id.min(i64::MAX as u64) as i64)
        .await;
    player
        .set_long(
            NAMESPACE,
            KEY_DAILY_OFF,
            state.daily_offset.min(i64::MAX as u64) as i64,
        )
        .await;
    player
        .set_long(
            NAMESPACE,
            KEY_WEEKLY_OFF,
            state.weekly_offset.min(i64::MAX as u64) as i64,
        )
        .await;
    player
        .set_string(NAMESPACE, KEY_DAILY_PROG, &pack_u32_arr(&state.daily_prog))
        .await;
    player
        .set_string(
            NAMESPACE,
            KEY_DAILY_CLAIMED,
            &pack_bool_arr(&state.daily_claimed),
        )
        .await;
    player
        .set_string(NAMESPACE, KEY_WEEKLY_PROG, &pack_u32_arr(&state.weekly_prog))
        .await;
    player
        .set_string(
            NAMESPACE,
            KEY_WEEKLY_CLAIMED,
            &pack_bool_arr(&state.weekly_claimed),
        )
        .await;
    player
        .set_int(
            NAMESPACE,
            KEY_TOTAL_DONE,
            state.total_done.min(i32::MAX as u32) as i32,
        )
        .await;
    player
        .set_long(
            NAMESPACE,
            KEY_TOTAL_SK_XP,
            state.total_sk_xp.min(i64::MAX as u64) as i64,
        )
        .await;
    player
        .set_int(
            NAMESPACE,
            KEY_TOTAL_SK_PTS,
            state.total_sk_pts.min(i32::MAX as u32) as i32,
        )
        .await;
}
