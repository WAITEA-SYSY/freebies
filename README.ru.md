<div align="center">

# 🎮 Freebies

**Главные скидки Steam и Epic Games и бесплатные раздачи — в одном маленьком приложении для Windows.**

[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)](#-скачать-и-запустить)
[![Rust](https://img.shields.io/badge/Rust-1.100%2B-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%20%2F%20eframe-3B82F6)](#-как-это-работает)
[![Один exe](https://img.shields.io/badge/один%20exe-4.7%20МБ-2EA043)](#-скачать-и-запустить)
[![Лицензия MIT](https://img.shields.io/badge/лицензия-MIT-22C55E)](LICENSE)

[English](README.md) · [**Русский**](README.ru.md)

<img src="docs/screenshot.jpg" alt="Freebies — вкладка «Скидки»" width="860">

</div>

## ✨ Возможности

- **🔥 Скидки как на ладони** — лучшие предложения Steam и Epic Games в одном списке: обложка, магазин,
  размер скидки, новая цена, зачёркнутая старая, сумма экономии и число отзывов Steam.
  По умолчанию список отсортирован **по популярности** — сверху известные игры.
- **🎛 Фильтры и сортировка** — Все / Steam / Epic Games; **по популярности** (по умолчанию),
  по **% скидки**, по **экономии** или по **цене**. Кнопка **«Открыть»** открывает страницу игры в браузере.
  Если игра со скидкой есть в обоих магазинах, она показывается один раз — остаётся вариант дешевле.
- **🎁 Вкладка «Халява»** — то, что сейчас отдают за **100% скидку** в обоих магазинах (игры и DLC).
  Один клик открывает карточку в Epic Games Launcher или Steam; уже открытые помечаются.
- **🔁 Тумблер «Автосбор халявы»** — включён: приложение прописывает автозапуск (при входе в систему
  и ежедневно в 19:40), само открывает карточки новых раздач и показывает уведомление.
  Выключен — записи автозапуска удаляются.
- **📦 Без установки** — один `freebies.exe` на 4.7 МБ (Windows 10/11 x64), без Python и Node.
  Настройки, состояние, логи и кэш картинок лежат в `%APPDATA%\Freebies`.

## 📸 Скриншоты

<div align="center">
<img src="docs/screenshot-freebies.jpg" alt="Freebies — вкладка «Халява»" width="860">
</div>

## ⬇️ Скачать и запустить

1. Скачай `freebies.exe` со страницы [**Releases**](../../releases/latest) — или [собери сам](#-сборка-из-исходников).
2. Запусти. Установщик не нужен: это один самодостаточный исполняемый файл.
3. Хочешь, чтобы новые раздачи открывались сами? Включи тумблер **«Автосбор халявы»** — приложение
   добавит задачу планировщика (`Freebies`, ежедневно в 19:40) и запись в автозагрузку.
   Выключишь тумблер — обе записи удалятся.
4. Перенёс exe в другое место? Просто запусти его оттуда — автозапуск обновится на новый путь.

> [!NOTE]
> exe не подписан, поэтому Windows SmartScreen может спросить подтверждение:
> **«Подробнее» → «Выполнить в любом случае»**.

## 🖥 Командная строка

| Команда | Что делает |
|---|---|
| `freebies.exe` | Открыть приложение |
| `freebies.exe --auto` | Плановый запуск: проверить халяву и открыть новую (только если автосбор включён) |
| `freebies.exe --check` | То же, но даже если автосбор выключен |
| `freebies.exe --check --force` | Заново открыть все бесплатные карточки |
| `freebies.exe --dry-run` | Только показать список бесплатного (пишется в лог) |
| `freebies.exe --open SLUG` | Открыть карточку Epic Games по page slug |
| `freebies.exe --open-steam ID` | Открыть карточку Steam по appid |
| `freebies.exe --notify "Заголовок" "Текст"` | Показать всплывающее уведомление |
| `freebies.exe --version` / `--help` | Версия / справка |

Логи: `%APPDATA%\Freebies\logs\app-ГГГГММДД.log`

## ⚙️ Настройки

`%APPDATA%\Freebies\config.json` создаётся при первом изменении:

| Поле | По умолчанию | Что значит |
|---|---|---|
| `country`, `locale` | `RU`, `ru` | Регион и язык витрины Epic |
| `steam_country` | `RU` | Регион цен Steam |
| `steam_enabled` | `true` | Проверять Steam |
| `steam_types` | `["game", "dlc"]` | Типы товаров Steam в «Халяве» (`game`, `dlc`, …) |
| `auto_collect` | `false` | Тумблер **«Автосбор халявы»** (ставится из GUI) |

## 🔍 Как это работает

- **Скидки Epic** — `store.epicgames.com/graphql` (`searchStoreQuery`, `onSale=true`):
  три выборки (дорогие, дешёвые, новинки), затем сортировка по проценту скидки.
  Cloudflare режет TLS-отпечаток Rust-клиентов, поэтому POST идёт через системный `curl.exe`
  (входит в Windows 10/11); если curl не найден — запасной путь через `ureq`.
- **Халява Epic** — `store-site-backend-static.ak.epicgames.com/freeGamesPromotions`:
  только акции с `discountPercentage == 0`, итоговой ценой `0` и активными датами.
- **Скидки Steam** — `store.steampowered.com/search/results?specials=1` (100 строк), список
  топ-продаж со скидкой (`filter=topsellers`) и `api/featuredcategories` (блок топ-скидок).
- **Популярность** — число отзывов Steam (`api/appdetails` → `recommendations.total`).
  Игры Steam берутся из списка топ-продаж со скидкой; названия Epic ищутся в Steam через
  `api/storesearch` по точному нормализованному названию. Кэш — `%APPDATA%\Freebies\popularity.json`, 7 дней.
- **Халява Steam** — поиск `maxprice=free&specials=1`, затем `api/appdetails` подтверждает тип товара
  и бесплатную лицензию (`is_free_license` с ценой 0 или `discount_percent == 100`).
- **Картинки** — превью 176×84, качаются в фоне и кэшируются в `%APPDATA%\Freebies\cache\img`
  (Epic отдаёт уменьшенную версию через `?resize=1&w=400`).
- **Интерфейс** — Rust + `egui` / `eframe` (OpenGL через `glow`), системный шрифт Segoe UI.

## 🛠 Сборка из исходников

Нужны Rust stable (MSVC) и Visual Studio Build Tools с C++ (линкер Windows SDK).

```bat
cargo build --release --locked
:: результат: target\release\freebies.exe (~4.7 МБ)
```

CI: [`.github/workflows/build.yml`](.github/workflows/build.yml) собирает exe на `windows-latest`
и прикрепляет его к GitHub Release при пуше тега `v*`.

## 📁 Структура проекта

```
src/main.rs   CLI-режимы и запуск GUI
src/app.rs    интерфейс egui: скидки, халява, тумблер, окно-уведомление
src/core.rs   сеть (Epic/Steam), конфиг, состояние, автозапуск, кэш картинок
docs/         скриншоты
```

## ⚠️ Оговорки

- Проект не связан с Epic Games, Valve и Steam; товарные знаки и обложки принадлежат правообладателям.
- Автоматизация противоречит ToS магазинов — используешь на свой риск.
- Приложение ничего не покупает и не нажимает «Оформить заказ»: только открывает карточки.
- Steam-клиент при открытии карточки товара со 100% скидкой может сам зарегистрировать бесплатную
  лицензию на аккаунт — это поведение Steam, а не приложения.
- Уведомления — собственное окно в правом нижнем углу: системные тосты на некоторых сборках Windows
  не работают.

## 📄 Лицензия

[MIT](LICENSE) © 2026 Freebies contributors

<div align="center">

[English](README.md) · [**Русский**](README.ru.md)

</div>
