use crate::{file_dialogs, sqlite};
use tauri::State;
async fn run<T: Send + 'static>(
    state: State<'_, sqlite::State>,
    task: impl FnOnce(sqlite::State) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || task(state))
        .await
        .map_err(|_| "No se pudo completar la operación SQLite.".to_owned())?
}
#[tauri::command]
pub async fn sqlite_open(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    read_only: bool,
) -> Result<Option<sqlite::ConnectionInfo>, String> {
    let Some(path) = file_dialogs::pick(app, "SQLite", &["sqlite", "sqlite3", "db"]).await? else {
        return Ok(None);
    };
    run(state, move |s| s.open(&path, read_only))
        .await
        .map(Some)
}
#[tauri::command]
pub async fn sqlite_create(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
) -> Result<Option<sqlite::ConnectionInfo>, String> {
    let Some(path) = file_dialogs::save(app, "SQLite", &["sqlite", "db"], "kubo.sqlite").await?
    else {
        return Ok(None);
    };
    run(state, move |s| s.create(&path)).await.map(Some)
}
#[tauri::command]
pub async fn sqlite_restore(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    operation_id: String,
) -> Result<Option<sqlite::ConnectionInfo>, String> {
    let job = state.start_transfer(&operation_id)?;
    let Some(source) =
        file_dialogs::pick(app.clone(), "SQLite", &["sqlite", "sqlite3", "db"]).await?
    else {
        return Ok(None);
    };
    job.check()?;
    let Some(target) =
        file_dialogs::save(app, "SQLite", &["sqlite", "db"], "kubo-restored.sqlite").await?
    else {
        return Ok(None);
    };
    job.check()?;
    run(state, move |s| s.restore(&source, &target, &job))
        .await
        .map(Some)
}
#[tauri::command]
pub async fn sqlite_disconnect(state: State<'_, sqlite::State>, id: String) -> Result<(), String> {
    run(state, move |s| s.disconnect(&id)).await
}
#[tauri::command]
pub async fn sqlite_catalog(
    state: State<'_, sqlite::State>,
    id: String,
) -> Result<Vec<sqlite::ObjectInfo>, String> {
    run(state, move |s| s.catalog(&id)).await
}
#[tauri::command]
pub async fn sqlite_describe(
    state: State<'_, sqlite::State>,
    id: String,
    object: String,
) -> Result<sqlite::Structure, String> {
    run(state, move |s| s.describe(&id, &object)).await
}
#[tauri::command]
pub async fn sqlite_read(
    state: State<'_, sqlite::State>,
    input: sqlite::ReadInput,
) -> Result<sqlite::DataPage, String> {
    run(state, move |s| s.read(input)).await
}
#[tauri::command]
pub async fn sqlite_mutate(
    state: State<'_, sqlite::State>,
    input: sqlite::MutationInput,
) -> Result<u64, String> {
    run(state, move |s| s.mutate(input)).await
}
#[tauri::command]
pub async fn sqlite_execute(
    state: State<'_, sqlite::State>,
    input: sqlite::QueryInput,
) -> Result<sqlite::QueryOutcome, String> {
    run(state, move |s| s.execute(input)).await
}
#[tauri::command]
pub fn sqlite_cancel(
    state: State<'_, sqlite::State>,
    id: String,
    operation_id: String,
) -> Result<(), String> {
    state.cancel(&id, &operation_id)
}
#[tauri::command]
pub async fn sqlite_export(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    id: String,
    object: String,
    operation_id: String,
) -> Result<Option<sqlite::TransferInfo>, String> {
    let job = state.start_transfer(&operation_id)?;
    let Some(path) = file_dialogs::save(app, "CSV", &["csv"], "kubo-sqlite.csv").await? else {
        return Ok(None);
    };
    job.check()?;
    run(state, move |s| s.export_csv(&id, &object, &path, &job))
        .await
        .map(Some)
}
#[tauri::command]
pub async fn sqlite_backup(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    id: String,
    operation_id: String,
) -> Result<Option<sqlite::TransferInfo>, String> {
    let job = state.start_transfer(&operation_id)?;
    let Some(path) =
        file_dialogs::save(app, "SQLite", &["sqlite", "db"], "kubo-backup.sqlite").await?
    else {
        return Ok(None);
    };
    job.check()?;
    run(state, move |s| s.backup(&id, &path, &job))
        .await
        .map(Some)
}
#[tauri::command]
pub async fn sqlite_import(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    id: String,
    object: String,
    typed: bool,
    operation_id: String,
) -> Result<Option<sqlite::TransferInfo>, String> {
    let job = state.start_transfer(&operation_id)?;
    let Some(path) = file_dialogs::pick(app, "CSV", &["csv"]).await? else {
        return Ok(None);
    };
    job.check()?;
    run(state, move |s| {
        s.import_csv(&id, &object, &path, typed, &job)
    })
    .await
    .map(Some)
}
#[tauri::command]
pub async fn sqlite_profiles(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
) -> Result<Vec<sqlite::Profile>, String> {
    let dir = file_dialogs::config_dir(&app)?;
    run(state, move |s| s.profiles(&dir)).await
}
#[tauri::command]
pub async fn sqlite_save_profile(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    id: String,
) -> Result<sqlite::Profile, String> {
    let dir = file_dialogs::config_dir(&app)?;
    run(state, move |s| s.save_profile(&dir, &id)).await
}
#[tauri::command]
pub async fn sqlite_remove_profile(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    profile_id: String,
) -> Result<(), String> {
    let dir = file_dialogs::config_dir(&app)?;
    run(state, move |s| s.remove_profile(&dir, &profile_id)).await
}
#[tauri::command]
pub async fn sqlite_open_profile(
    app: tauri::AppHandle,
    state: State<'_, sqlite::State>,
    profile_id: String,
) -> Result<sqlite::ConnectionInfo, String> {
    let dir = file_dialogs::config_dir(&app)?;
    run(state, move |s| s.open_profile(&dir, &profile_id)).await
}
#[tauri::command]
pub fn sqlite_cancel_transfer(
    state: State<'_, sqlite::State>,
    operation_id: String,
) -> Result<(), String> {
    state.cancel_transfer(&operation_id)
}
