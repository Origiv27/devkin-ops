mod commands;
mod git;
mod github;
mod os;
mod storage;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("");
                let _ = window.set_decorations(false);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_external_url,
            commands::select_folder,
            commands::select_ssh_file,
            commands::open_in_folder,
            commands::open_in_vscode,
            commands::get_accounts,
            commands::save_account,
            commands::delete_account,
            commands::set_active_account,
            commands::get_recent_projects,
            commands::add_recent_project,
            commands::remove_recent_project,
            commands::clear_recent_projects,
            commands::validate_pat_token,
            commands::start_device_flow,
            commands::poll_device_token,
            commands::list_repositories,
            commands::delete_repository,
            commands::check_repo_exists,
            commands::get_git_status,
            commands::init_git_repo,
            commands::apply_account_to_repo_cmd,
            commands::publish_repo_cmd,
            commands::unlink_remote_cmd,
            commands::add_to_gitignore_cmd,
            commands::sync_remote_cmd,
            commands::pull_repo_cmd,
            commands::get_branches_cmd,
            commands::checkout_branch_cmd,
            commands::create_branch_cmd,
            commands::get_file_diff_cmd,
            commands::stage_file_cmd,
            commands::unstage_file_cmd,
            commands::stage_all_cmd,
            commands::unstage_all_cmd,
            commands::discard_file_changes_cmd
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevKin Ops");
}
