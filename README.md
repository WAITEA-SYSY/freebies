<div align="center">

# 🎮 Freebies

**Top discounts from Steam & Epic Games and free game giveaways — in one small Windows app.**

[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)](#-download--run)
[![Rust](https://img.shields.io/badge/Rust-1.100%2B-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%20%2F%20eframe-3B82F6)](#-how-it-works)
[![Single exe](https://img.shields.io/badge/single%20exe-4.7%20MB-2EA043)](#-download--run)
[![License MIT](https://img.shields.io/badge/license-MIT-22C55E)](LICENSE)

[**English**](README.md) · [Русский](README.ru.md)

<img src="docs/screenshot.jpg" alt="Freebies — discounts tab" width="860">

</div>

## ✨ Features

- **🔥 Discounts at a glance** — top deals from Steam and Epic Games in one list: cover, store badge,
  discount, new price, struck-through old price, how much you save and how many Steam reviews the game has.
  By default the list is sorted **by popularity**, so well-known games come first.
- **🎛 Filters & sorting** — All / Steam / Epic Games; sort by **popularity** (default), **discount %**,
  **savings**, or **price**. The **Open** button launches the store page in your browser.
  A game that is on sale in both stores is shown once — the cheaper option wins.
- **🎁 Freebies tab** — what is currently **100% off** in both stores (games and DLC).
  One click opens the card in Epic Games Launcher or Steam, and already-opened items are marked.
- **🔁 Auto-collect toggle** — when **ON**, the app registers autostart (at sign-in and daily at 19:40),
  opens cards for new giveaways by itself and shows a popup. Turn it **OFF** and those scheduled entries are removed.
- **📦 Zero install** — a single 4.7 MB `freebies.exe` (Windows 10/11 x64), no Python or Node needed.
  Settings, state, logs and the image cache live in `%APPDATA%\Freebies`.

## 📸 Screenshots

<div align="center">
<img src="docs/screenshot-freebies.jpg" alt="Freebies — giveaways tab" width="860">
</div>

## ⬇️ Download & run

1. Grab `freebies.exe` from the [**Releases**](../../releases/latest) page — or [build it yourself](#-build-from-source).
2. Double-click it. There is no installer: it is one self-contained executable.
3. Want new giveaways opened automatically? Flip **Auto-collect freebies** ON — the app adds a
   scheduled task (`Freebies`, daily at 19:40) and an autostart entry. Switching it OFF removes both.
4. Moved the exe somewhere else? Just launch it from the new location — autostart updates to the new path.

> [!NOTE]
> The exe is not code-signed, so Windows SmartScreen may ask for confirmation:
> **More info → Run anyway**.

## 🖥 Command line

| Command | What it does |
|---|---|
| `freebies.exe` | Open the app |
| `freebies.exe --auto` | Scheduled run: check giveaways and open new ones (only if auto-collect is ON) |
| `freebies.exe --check` | Same, but even if auto-collect is OFF |
| `freebies.exe --check --force` | Re-open every free card |
| `freebies.exe --dry-run` | Only list current freebies (written to the log) |
| `freebies.exe --open SLUG` | Open an Epic Games card by page slug |
| `freebies.exe --open-steam ID` | Open a Steam card by appid |
| `freebies.exe --notify "Title" "Body"` | Show the popup notification |
| `freebies.exe --version` / `--help` | Version / help |

Logs: `%APPDATA%\Freebies\logs\app-YYYYMMDD.log`

## ⚙️ Configuration

`%APPDATA%\Freebies\config.json` is created on first change:

| Field | Default | Meaning |
|---|---|---|
| `country`, `locale` | `RU`, `ru` | Epic storefront region and language |
| `steam_country` | `RU` | Steam price region |
| `steam_enabled` | `true` | Check Steam |
| `steam_types` | `["game", "dlc"]` | Steam product types shown in Freebies (`game`, `dlc`, …) |
| `auto_collect` | `false` | The **Auto-collect freebies** toggle (set from the GUI) |

## 🔍 How it works

- **Epic discounts** — `store.epicgames.com/graphql` (`searchStoreQuery`, `onSale=true`):
  three selections (expensive, cheap, new releases), then sorted by discount percentage.
  Cloudflare blocks Rust clients' TLS fingerprint, so the POST goes through the built-in Windows
  `curl.exe`; if curl is missing, the app falls back to `ureq`.
- **Epic giveaways** — `store-site-backend-static.ak.epicgames.com/freeGamesPromotions`:
  only offers with `discountPercentage == 0`, final price `0` and active dates.
- **Steam discounts** — `store.steampowered.com/search/results?specials=1` (100 rows), the
  top-sellers-on-sale list (`filter=topsellers`) plus `api/featuredcategories` (top specials block).
- **Popularity** — the number of Steam reviews (`api/appdetails` → `recommendations.total`).
  Steam games are taken from the top-sellers-on-sale list; Epic titles are matched to Steam by exact
  normalized name via `api/storesearch`. Review counts are cached in
  `%APPDATA%\Freebies\popularity.json` for 7 days.
- **Steam giveaways** — search `maxprice=free&specials=1`, then `api/appdetails` confirms the product
  type and a free licence (`is_free_license` with price 0 or `discount_percent == 100`).
- **Images** — 176×84 thumbnails downloaded in the background and cached in `%APPDATA%\Freebies\cache\img`
  (Epic serves a resized version via `?resize=1&w=400`).
- **UI** — Rust + `egui` / `eframe` (OpenGL via `glow`), system Segoe UI font.

## 🛠 Build from source

Requirements: Rust stable (MSVC) and Visual Studio Build Tools with C++ (Windows SDK linker).

```bat
cargo build --release --locked
:: result: target\release\freebies.exe (~4.7 MB)
```

CI: [`.github/workflows/build.yml`](.github/workflows/build.yml) builds the exe on `windows-latest`
and attaches it to a GitHub Release when a `v*` tag is pushed.

## 📁 Project structure

```
src/main.rs   CLI modes and GUI launcher
src/app.rs    egui UI: discounts, freebies, toggle, notification window
src/core.rs   network (Epic/Steam), config, state, autostart, image cache
docs/         screenshots
```

## ⚠️ Notes

- Not affiliated with Epic Games, Valve or Steam. Trademarks and artwork belong to their owners.
- Automation conflicts with the stores' Terms of Service — use at your own risk.
- The app never buys anything and never clicks “Place order”: it only opens store cards.
- When the Steam client opens a 100%-off item page, it may register the free licence by itself —
  that is Steam's behaviour, not the app's.
- Notifications are a custom popup window in the bottom-right corner, because system toasts do not
  work on some Windows builds.

## 📄 License

[MIT](LICENSE) © 2026 Freebies contributors

<div align="center">

[**English**](README.md) · [Русский](README.ru.md)

</div>
