# Changelog

## 0.1.1 (build 7) - 2026-12-24
- Hardened the `NXSkills` reward bridge: checks whether `nxskills` is loaded (`nxskills:use`), clamps XP/points to command bounds (`50_000` XP / `50` pts) with warnings before updating totals, and reflects actual link state in the GUI.
- Restricted `KillMob` quest hit tracking to hostile mobs only (including 26.4 mobs) with a 30-second TTL and oldest-entry eviction instead of clearing the full hit map.
- Made `/nxquests admin reroll` player lookup case-insensitive, updated stale `SkillsTree` config comments to `NXSkills`, and marked automated GitHub releases as full releases (`prerelease: false`, `make_latest: true`).

## 0.1.1 (build 6) - 2026-12-24
- Made `/nxquests` the primary command (`["nxquests", "quest", "quests", "q"]`) to follow standard `/pluginname help` command patterns (Pumpkin Market Guideline 4.2.1), keeping all short aliases.
- Updated `/nxquests help` and startup log to display `/nxquests` commands and list aliases.
- Kept package version at `0.1.1` and tracked this update as `build 6`.

## 0.1.1 (build 5) - 2026-12-23
- Fixed back-to-back food eating skipping `EatFood` quest credit on every second item when the next `PlayerItemConsumeEvent` arrived before the previous poll cleared.
- Added follow-up tracking (`apply_consume_event` + `AwardAndRearm`) and tightened polling (`1` tick first check, `2` tick interval, `24` polls / `47` ticks) to match `NXSkills` build 9.
- Kept package version at `0.1.1` and tracked this update as `build 5`.

## 0.1.1 (build 4) - 2026-12-23
- Fixed the same food-consume exploit as `NXSkills` where spam right-clicking an Enchanted Golden Apple (or other food/drink) without finishing eating counted toward `EatFood` quests.
- Verified real consumption by checking that total matching item count (storage + offhand) actually decreases within 46 ticks, deduplicating repeat events per item, and cancelling pending checks on `PlayerDropItemEvent`, `InventoryClickEvent`, or `PlayerLeaveEvent`.
- Kept package version at `0.1.1` and tracked this update as `build 4`.

## 0.1.1 (build 3) - 2026-12-23
- Renamed plugin from `QuestBoard` to **`NXQuests`** (`nxquests.wasm`), part of the **NX** suite by JustSEMI.
- Declared required dependency `dependencies: ["nxcore"]` (`NXCore`).
- Switched permissions to `nxquests:use` and `nxquests:admin`, added `/nxquests` command alias (keeping `/quest`, `/quests`, `/q`).
- Switched primary NBT namespace to `nxquests` with automatic one-time fallback read from legacy `questboard` saves.
- Accepted both `nxskills_integration` and legacy `skillstree_integration` in `config.toml`.
- Kept package version at `0.1.1` and tracked this update as `build 3`.

## 0.1.1 (build 2) - 2026-12-23
- Expanded `config.toml` (`config_version = 2`) into `[general]`, `[rewards]`, `[notifications]`, and `[quest_overrides]` so server owners can tune XP multipliers, target scaling, bonus skill points, vanilla item multipliers, Creative toggle, completion/claim notifications, sound presets, and individual quest overrides (`target.<id>`, `xp.<id>`, `pts.<id>`, `reward.<id> = "item:count"`).
- Added screen title/subtitle alerts on quest completion and switched overlay notices to `send_system_message(msg, true)` to match `SkillsTree`.
- Added automatic backup (`config.toml.bak`) and one-time upgrade when loading older flat `config.toml` files.
- Kept package version at `0.1.1` and tracked this update as `build 2`.

## 0.1.1 - 2026-12-23
- Declared `fs.read.data` and `fs.write.data` in `PluginMetadata.permissions` for Pumpkin's WASI sandbox.
- Guarded `create_dir_all` against empty or pre-existing data folders and included the resolved path in startup warnings.

## 0.1.0 - 2026-12-23
- Initial release with 5 Daily quests (12-template pool, UTC daily rollover) and 5 Weekly quests (10-template pool, Monday UTC rollover).
- Added 9x6 Chest GUI with Daily/Weekly tabs, countdown timers, progress bars, Claim All (`slot 8`), and in-place slot updates.
- Added optional console-command integration with `SkillsTree` (`v0.4.4+`) awarding branch XP and bonus skill points alongside vanilla item rewards.
- Added anti-exploit guards for player-placed blocks and unripe crops, compact NBT persistence (`questboard`), `config.toml`, EN/ID support, and MIT `LICENSE`.
