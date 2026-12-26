# NXQuests

English | [Bahasa Indonesia](README.id.md)

Daily and weekly survival quest board for Pumpkin `0.3.0+`, by **JustSEMI**. Requires **`NXCore`**; optionally rewards **`NXSkills`** XP and points.

- License: MIT | Target: `wasm32-wasip3`
- Permissions: `nxquests:command` (allow), `nxquests:command.menu` (allow), `nxquests:command.claim` (allow), `nxquests:command.info` (allow), `nxquests:command.help` (allow), `nxquests:command.reroll` (OP level 2), `nxquests:command.reload` (OP level 2)
- Features: 5 daily quests (00:00 UTC reset, 12 templates), 5 weekly quests (Monday 00:00 UTC reset, 10 templates), `9x6` Chest GUI with Claim All, and placed-block / crop-age / food-consume anti-exploit checks.

## Commands

Aliases: `/nxquests`, `/quest`, `/quests`, `/q`

- `/nxquests` (`/nxquests daily` | `/nxquests weekly`): open the quest board
- `/nxquests claim`: claim all finished rewards
- `/nxquests info`: view progress and reset timers
- `/nxquests version` (`/nxquests ver`) / `/nxquests help`: show version or help
- `/nxquests reload`: reload `config.toml` (OP or console)
- `/nxquests reroll <player>`: reroll a player's quests (OP or console)

## Config

Generated at `plugins/data/nxquests/config.toml`. Defaults to `lang = "en"` (set `"id"` for Indonesian). Set `nxskills_integration = false` to run without `NXSkills`, or customize reward multipliers, sounds, and per-quest overrides, then run `/quest reload`.

## Install

```sh
cargo build --release --target wasm32-wasip3
```

Copy `nxquests.wasm` and `nxcore.wasm` (plus optional `nxskills.wasm`) into `<server>/plugins/`, then restart Pumpkin. Existing `questboard` player data migrates automatically on read.

## Contributing

Contributions, bug reports, and forks are welcome. Open an issue or pull request if you want to improve or extend this plugin.
