mod beat;
mod edit;
mod export;
mod media;
mod prompt;
mod timeline;

use prompt::{apply_prompt, PromptResult};
use timeline::{
    add_audio_track, analyze_project_beats, build_project_from_paths, project_to_export_segments,
    scan_folder_for_videos, TimelineProject,
};
use export::export_timeline;
use media::{probe_media, MediaError, MediaProbe};
use tauri_plugin_dialog::DialogExt;

fn err_string(e: MediaError) -> String {
    e.to_string()
}

#[tauri::command]
fn probe_video(path: String) -> Result<MediaProbe, String> {
    probe_media(&path).map_err(err_string)
}

#[tauri::command]
async fn pick_video_files(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let files = app
        .dialog()
        .file()
        .add_filter("Video", &["mp4", "mov", "m4v", "webm", "mkv"])
        .blocking_pick_files();
    Ok(files
        .map(|paths| paths.into_iter().map(|p| p.to_string()).collect())
        .unwrap_or_default())
}

#[tauri::command]
async fn pick_video_folder(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let folder = app.dialog().file().blocking_pick_folder();
    match folder {
        Some(path) => scan_folder_for_videos(&path.to_string()).map_err(err_string),
        None => Ok(vec![]),
    }
}

#[tauri::command]
async fn pick_audio_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let file = app
        .dialog()
        .file()
        .add_filter("Audio", &["mp3", "wav", "m4a", "aac", "flac"])
        .blocking_pick_file();
    Ok(file.map(|p| p.to_string()))
}

#[tauri::command]
async fn pick_export_path(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let file = app
        .dialog()
        .file()
        .set_file_name("reprompt-export.mp4")
        .blocking_save_file();
    Ok(file.map(|p| p.to_string()))
}

#[tauri::command]
fn import_videos(paths: Vec<String>) -> Result<TimelineProject, String> {
    build_project_from_paths(&paths).map_err(err_string)
}

#[tauri::command]
fn add_music_track(mut project: TimelineProject, path: String) -> Result<TimelineProject, String> {
    add_audio_track(&mut project, &path).map_err(err_string)?;
    Ok(project)
}

#[tauri::command]
fn detect_beats(mut project: TimelineProject) -> Result<TimelineProject, String> {
    analyze_project_beats(&mut project).map_err(err_string)?;
    Ok(project)
}

#[tauri::command]
fn run_prompt(project: TimelineProject, prompt: String) -> Result<PromptResult, String> {
    apply_prompt(project, &prompt).map_err(err_string)
}

#[tauri::command]
fn export_project(project: TimelineProject, output_path: String) -> Result<(), String> {
    let segments = project_to_export_segments(&project);
    export_timeline(&segments, &project.audio_tracks, &output_path).map_err(err_string)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            probe_video,
            pick_video_files,
            pick_video_folder,
            pick_audio_file,
            pick_export_path,
            import_videos,
            add_music_track,
            detect_beats,
            run_prompt,
            export_project,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
