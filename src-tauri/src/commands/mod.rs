pub mod artwork;
pub mod bindings;
pub mod clients;
pub mod collections;
pub mod deck;
pub mod deck_setup;
pub mod game;
pub mod library;
pub mod settings;
pub mod support;
pub mod uninstall;
pub mod updates;
pub mod vibepollo;

/// One invoke handler for the window. Each area lists its own commands; a command's name starts
/// with its area (`deck_sync`, `library_snapshot`), which picks the list to dispatch to.
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    let (artwork, clients, collections, deck, game) = (artwork::handler(), clients::handler(), collections::handler(), deck::handler(), game::handler());
    let (library, settings, support, uninstall, updates, vibepollo) = (library::handler(), settings::handler(), support::handler(), uninstall::handler(), updates::handler(), vibepollo::handler());
    move |invoke| match area(invoke.message.command()) {
        Some("artwork" | "sgdb") => artwork(invoke),
        Some("clients") => clients(invoke),
        Some("collections") => collections(invoke),
        Some("deck") => deck(invoke),
        Some("game") => game(invoke),
        Some("library" | "activity") => library(invoke),
        Some("settings" | "steam") => settings(invoke),
        Some("support" | "troubleshoot" | "report") => support(invoke),
        Some("uninstall") => uninstall(invoke),
        Some("update") => updates(invoke),
        Some("vibepollo") => vibepollo(invoke),
        _ => false,
    }
}

pub(crate) fn area(command: &str) -> Option<&str> {
    command.split_once('_').map(|(area, _)| area)
}

#[cfg(test)]
mod tests {
    /// Every command must be in its file's handler list, and its name must route to that file.
    #[test]
    fn every_command_is_listed_and_routed_to_its_area() {
        let routes = [
            ("artwork", &["artwork", "sgdb"][..]),
            ("clients", &["clients"]),
            ("collections", &["collections"]),
            ("deck", &["deck"]),
            ("deck_setup", &["deck"]),
            ("game", &["game"]),
            ("library", &["library", "activity"]),
            ("settings", &["settings", "steam"]),
            ("support", &["support", "troubleshoot", "report"]),
            ("uninstall", &["uninstall"]),
            ("updates", &["update"]),
            ("vibepollo", &["vibepollo"]),
        ];
        let source = |file: &str| std::fs::read_to_string(format!("{}/src/commands/{file}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let bindings = source("bindings");
        let mut count = 0;
        for (file, areas) in routes {
            let text = source(file);
            assert!(!text.contains("reqwest"), "{file}.rs: HTTP belongs in the domain modules, called through crate::blocking");
            let list = source(if file == "deck_setup" { "deck" } else { file });
            let list = &list[list.find("generate_handler![").expect("handler list")..];
            let list = &list[..list.find(']').unwrap()];
            for name in text.split("#[tauri::command]").skip(1).filter_map(|rest| rest.split("fn ").nth(1)?.split('(').next()) {
                count += 1;
                assert!(areas.contains(&super::area(name).unwrap_or("")), "{name} in {file}.rs does not start with its area");
                assert!(list.split([',', ':', ' ', '\n', '[']).any(|item| item == name), "{name} is missing from the handler list");
                assert!(bindings.contains(&format!("::{name},")), "{name} is missing from commands/bindings.rs");
            }
        }
        for (file, body) in routes.iter().flat_map(|(file, _)| source(file).split("#[tauri::command]").skip(1).map(|rest| (*file, rest.to_owned())).collect::<Vec<_>>()) {
            // Async commands never block the runtime: they hand sync work to `blocking` (or
            // `with_game_edit`, which uses it), or only await async APIs (the updater).
            if body.trim_start().split('(').next().is_some_and(|head| head.contains("async fn")) {
                let body = &body[..body
                    .find(
                        "
}
",
                    )
                    .unwrap_or(body.len())];
                assert!(file == "updates" || body.contains("blocking(") || body.contains("with_game_edit("), "an async command in {file}.rs does blocking work outside crate::blocking");
            }
        }
        assert!(count >= 69, "found only {count} commands");
    }
}
