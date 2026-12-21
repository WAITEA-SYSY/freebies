#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;

fn print_help() {
    println!("Freebies {} — скидки Steam и Epic Games + халява\n", env!("CARGO_PKG_VERSION"));
    println!("Запуск без аргументов открывает приложение.\n");
    println!("Аргументы:");
    println!("  --auto               проверить халяву и открыть новые карточки (если автосбор включён)");
    println!("  --check              то же, но даже если автосбор выключен");
    println!("  --force              открыть все бесплатные карточки заново (с --check/--dry-run)");
    println!("  --dry-run            только показать список бесплатных игр");
    println!("  --open SLUG          открыть карточку Epic по slug");
    println!("  --open-steam ID      открыть карточку Steam по appid");
    println!("  --notify TITLE BODY  показать всплывающее уведомление");
    println!("  --version, --help");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // в release-сборке нет консоли; для CLI-режимов цепляемся к консоли родителя
    #[cfg(windows)]
    if !args.is_empty() {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));

    if has("--help") || has("-h") {
        print_help();
        return;
    }
    if has("--version") || has("-V") {
        println!("freebies {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if has("--notify") {
        if let Some(i) = args.iter().position(|a| a == "--notify") {
            let title = args.get(i + 1).cloned().unwrap_or_else(|| "Freebies".into());
            let body = args.get(i + 2).cloned().unwrap_or_default();
            app::run_notify(title, body);
            return;
        }
    }

    if has("--open") {
        if let Some(i) = args.iter().position(|a| a == "--open") {
            let slug = args.get(i + 1).cloned().unwrap_or_default();
            match core::open_epic_card(&slug) {
                Ok(()) => return,
                Err(e) => {
                    eprintln!("не открылось: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
    if has("--open-steam") {
        if let Some(i) = args.iter().position(|a| a == "--open-steam") {
            let id = args.get(i + 1).cloned().unwrap_or_default();
            match core::open_steam_card(&id) {
                Ok(()) => return,
                Err(e) => {
                    eprintln!("не открылось: {e}");
                    std::process::exit(1);
                }
            }
        }
    }

    if has("--dry-run") || has("--list") {
        let cfg = core::load_config();
        let _ = core::collect_check(&cfg, has("--force"), true, false);
        return;
    }

    if has("--check") || has("--auto") {
        let cfg = core::load_config();
        if has("--auto") && !cfg.auto_collect {
            core::log("автосбор халявы выключен (auto_collect=false) — выхожу");
            return;
        }
        core::log("проверяю халяву");
        let _ = core::collect_check(&cfg, has("--force"), false, true);
        return;
    }

    app::run();
}
