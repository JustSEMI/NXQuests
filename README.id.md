# NXQuests

[English](README.md) | Bahasa Indonesia

Plugin papan misi survival harian dan mingguan untuk Pumpkin `0.3.0+`, dibuat oleh **JustSEMI**. Wajib menggunakan **`NXCore`**; opsional terhubung ke **`NXSkills`** untuk hadiah XP dan poin skill.

- Versi: `v0.1.1` (build `5`) | Lisensi: MIT | Target: `wasm32-wasip3`
- Izin: `nxquests:use` (default allow), `nxquests:admin` (OP level 2)
- Fitur: 5 misi harian (reset 00:00 UTC dari 12 template), 5 misi mingguan (reset Senin 00:00 UTC dari 10 template), GUI Chest `9x6` dengan tombol Claim All, serta proteksi anti-exploit untuk blok buatan pemain, umur tanaman, dan konsumsi makanan.

## Perintah

Alias: `/quest`, `/nxquests`, `/quests`, `/q`

- `/quest` (`/quest daily` | `/quest weekly`): membuka papan misi
- `/quest claim`: mengklaim semua hadiah misi yang sudah selesai
- `/quest info`: melihat progres dan hitung mundur reset
- `/quest version` (`/quest ver`) / `/quest help`: menampilkan versi atau bantuan
- `/quest admin reload`: memuat ulang `config.toml` (OP atau konsol)
- `/quest admin reroll <player>`: mengacak ulang misi pemain (OP atau konsol)

## Config

Dibuat otomatis di `plugins/data/nxquests/config.toml` (`config_version = 2`). Bahasa default adalah `lang = "en"` (ubah ke `"id"` untuk Bahasa Indonesia). Set `nxskills_integration = false` jika ingin dijalankan tanpa `NXSkills`, atau atur pengali hadiah, suara, dan override tiap misi lalu jalankan `/quest admin reload`.

## Instalasi

```sh
cargo build --release
```

Salin `nxquests.wasm` dan `nxcore.wasm` (plus opsional `nxskills.wasm`) ke `<server>/plugins/`, lalu restart Pumpkin. Data pemain lama dari `questboard` dimigrasi otomatis saat dibaca.

## Kontribusi

Kontribusi, laporan bug, dan fork sangat terbuka. Silakan buka issue atau pull request jika ingin memperbaiki atau mengembangkan plugin ini.
