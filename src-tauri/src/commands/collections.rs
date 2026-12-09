use crate::*;
use serde::Serialize;
use std::{fs, path::Path};
use tauri::State;

pub(crate) fn app_store_id(game: Option<&Game>, app: &serde_json::Value, meta: &collections::MetaCache) -> Option<u32> {
    game.and_then(|game| game_store_id(game, meta))
        .or_else(|| app["steam-id"].as_str().and_then(|id| id.parse().ok()))
        .or_else(|| app["cmd"].as_str().and_then(|cmd| cmd.split("rungameid/").nth(1)).and_then(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()))
}

pub(crate) fn game_store_id(game: &Game, meta: &collections::MetaCache) -> Option<u32> {
    artwork::store_id(game).or_else(|| meta.names.get(&game.name).copied().filter(|id| *id != 0))
}

pub(crate) fn fill_meta(dir: &Path, games: &[Game], catalog: &catalog::Catalog) -> collections::MetaCache {
    let file = dir.join("meta.json");
    let mut cache: collections::MetaCache = collections::load(&file);
    let mut changed = false;
    for game in games {
        if artwork::store_id(game).is_none() && cache.names.get(&game.name).is_none_or(|id| *id == 0) {
            let found = collections::search_terms(&game.name).iter().find_map(|term| catalog.search(term).ok()).unwrap_or(0);
            changed |= cache.names.insert(game.name.clone(), found) != Some(found);
        }
        if let Some(id) = game_store_id(game, &cache)
            && let std::collections::btree_map::Entry::Vacant(slot) = cache.apps.entry(id)
            && let Ok(meta) = catalog.app_meta(id)
        {
            slot.insert(meta);
            changed = true;
        }
    }
    if changed {
        let _ = collections::save(&file, &cache);
    }
    cache
}

pub(crate) fn build_facts(games: &[Game], deck: &std::collections::BTreeSet<String>, meta: &collections::MetaCache) -> Vec<collections::Facts> {
    games
        .iter()
        .map(|game| {
            let info = game_store_id(game, meta).and_then(|id| meta.apps.get(&id));
            collections::Facts {
                key: game.key(),
                steam: game.app_id.is_some(),
                vibepollo: game.vibepollo.is_some(),
                deck: on_deck(deck, &game.key()),
                kind: info.map(collections::kind_of).filter(|kind| !kind.is_empty()).unwrap_or_else(|| "game".into()),
                tags: info.map_or_default(collections::normalize),
            }
        })
        .collect()
}

pub(crate) fn load_store(dir: &Path, facts: &[collections::Facts]) -> Result<collections::Store> {
    let file = dir.join("collections.json");
    let mut store: collections::Store = collections::load(&file);
    if collections::migrate_dynamic(&mut store, facts) {
        collections::save(&file, &store)?;
    }
    Ok(store)
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CollectionView {
    #[serde(flatten)]
    collection: collections::Collection,
    members: Vec<String>,
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CollectionsView {
    collections: Vec<CollectionView>,
}

pub(crate) fn collections_snapshot(shared: &Shared, fetch: bool) -> Result<CollectionsView> {
    let (games, dir, deck) = {
        let running = shared.lock().text()?;
        (running.view.games.clone(), running.data_dir.clone().ok_or("The app data folder is not ready.")?, running.deck.clone())
    };
    let meta = if fetch { fill_meta(&dir, &games, &catalog::Catalog::new()?) } else { collections::load(&dir.join("meta.json")) };
    let facts = build_facts(&games, &deck, &meta);
    let store = load_store(&dir, &facts)?;
    let collections = store.collections.iter().map(|collection| CollectionView { members: collections::members(collection, &facts), collection: collection.clone() }).collect();
    Ok(CollectionsView { collections })
}

#[tauri::command]
pub(crate) async fn collections_view(fetch: bool, state: State<'_, Shared>) -> Result<CollectionsView> {
    let shared = state.inner().clone();
    blocking(move || collections_snapshot(&shared, fetch)).await
}

#[tauri::command]
pub(crate) async fn collections_save(list: Vec<collections::Collection>, state: State<'_, Shared>) -> Result<CollectionsView> {
    let shared = state.inner().clone();
    blocking(move || {
        let dir = shared.lock().text()?.data_dir.clone().ok_or("The app data folder is not ready.")?;
        let file = dir.join("collections.json");
        let mut store: collections::Store = collections::load(&file);
        let old = std::mem::take(&mut store.collections);
        store.collections = list
            .into_iter()
            .map(|mut collection| {
                if let Some(stored) = old.iter().find(|stored| stored.dynamic && stored.id == collection.id) {
                    collection.dynamic = true;
                    collection.rule = stored.rule.clone();
                }
                collection
            })
            .collect();
        collections::save(&file, &collections::sanitize(store))?;
        collections_snapshot(&shared, false)
    })
    .await
}

#[tauri::command]
pub(crate) async fn collections_sync_pc(state: State<'_, Shared>) -> Result<String> {
    let shared = state.inner().clone();
    blocking(move || {
        let (games, dir, deck) = {
            let running = shared.lock().text()?;
            if running.view.busy {
                return Err(crate::AppError::busy());
            }
            (running.view.games.clone(), running.data_dir.clone().ok_or("The app data folder is not ready.")?, running.deck.clone())
        };
        let file = dir.join("collections.json");
        let facts = build_facts(&games, &deck, &collections::load(&dir.join("meta.json")));
        let mut store = load_store(&dir, &facts)?;
        let ids = |keys: Vec<String>| keys.iter().filter_map(|key| games.iter().find(|game| &game.key() == key)).filter_map(|game| game.app_id.or(game.shortcut_id)).collect::<Vec<u32>>();
        let lists: Vec<(String, String, Vec<u32>)> = store
            .collections
            .iter()
            .filter(|collection| collection.sync_pc)
            .map(|collection| (collection.id.clone(), collection.name.clone(), ids(collections::members(collection, &facts))))
            .collect();
        let removed: Vec<String> = store.synced_pc.iter().filter(|id| !lists.iter().any(|(list, _, _)| list == *id)).cloned().collect();
        let steam = steam::Steam::locate()?;
        let folder = steam.shortcuts.parent().ok_or("Missing Steam config folder.")?.join("cloudstorage");
        let was_running = steam.running()?;
        if was_running {
            if !settings::current().restart_idle_steam {
                return Err("Close Steam first, or turn on Restart Steam automatically.".into());
            }
            steam.stop_idle()?;
        }
        let collections_path = folder.join("cloud-storage-namespace-1.json");
        let namespaces_path = folder.join("cloud-storage-namespaces.json");
        let text = fs::read_to_string(&collections_path).unwrap_or_default();
        let namespaces = fs::read_to_string(&namespaces_path).unwrap_or_default();
        if !text.is_empty() {
            system::write_bytes(folder.join("cloud-storage-namespace-1.json.pre-fit.bak"), &text).text()?;
        }
        let mut all: Vec<(&str, &str, Vec<u32>)> = lists.iter().map(|(id, name, apps)| (id.as_str(), name.as_str(), apps.clone())).collect();
        all.extend(removed.iter().map(|id| (id.as_str(), "", Vec::new())));
        let now = crate::now();
        let (json, version) = deck::collections(&text, &all, now, deck::namespace_version(&namespaces))?;
        fs::create_dir_all(&folder).text()?;
        system::write_bytes(&collections_path, json).text()?;
        system::write_bytes(&namespaces_path, deck::namespaces(&namespaces, version)).text()?;
        if was_running {
            steam.restart()?;
        }
        store.synced_pc = lists.iter().map(|(id, _, _)| id.clone()).collect();
        collections::save(&file, &store)?;
        let count = lists.len();
        event(&shared, "collections", None, "Collections synced to Steam", format!("{count} collection(s) written to {}. {} removed.", collections_path.display(), removed.len()));
        Ok(format!("{count} collection(s) synced to Steam on this PC."))
    })
    .await
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![collections_view, collections_save, collections_sync_pc]
}
