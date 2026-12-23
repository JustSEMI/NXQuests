# NXQuests

English | [Bahasa Indonesia](README.id.md)

Daily and weekly survival quest board for Pumpkin `0.3.0+`, by **JustSEMI**. Requires **`NXCore`**; optionally rewards **`NXSkills`** XP and points.

- Version: `v0.1.1` (build `5`) | License: MIT | Target: `wasm32-wasip3`
- Permissions: `nxquests:use` (allow), `nxquests:admin` (OP level 2)
- Features: 5 daily quests (00:00 UTC reset, 12 templates), 5 weekly quests (Monday 00:00 UTC reset, 10 templates), `9x6` Chest GUI with Claim All, and placed-block / crop-age / food-consume anti-exploit checks.

## Commands

Aliases: `/quest`, `/nxquests`, `/quests`, `/q`

- `/quest` (`/quest daily` | `/quest weekly`): open the quest board
- `/quest claim`: claim all finished rewards
- `/quest info`: view progress and reset timers
- `/quest version` (`/quest ver`) / `/quest help`: show version or help
- `/quest admin reload`: reload `config.toml` (OP or console)
- `/quest admin reroll <player>`: reroll a player's quests (OP or console)

## Config

Generated at `plugins/data/nxquests/config.toml` (`config_version = 2`). Defaults to `lang = "en"` (set `"id"` for Indonesian). Set `nxskills_integration = false` to run without `NXSkills`, or customize reward multipliers, sounds, and per-quest overrides, then run `/quest admin reload`.

## Install

```sh
cargo build --release
```

Copy `nxquests.wasm` and `nxcore.wasm` (plus optional `nxskills.wasm`) into `<server>/plugins/`, then restart Pumpkin. Existing `questboard` player data migrates automatically on read.

## Contributing

Contributions, bug reports, and forks are welcome. Open an issue or pull request if you want to improve or extend this plugin.
