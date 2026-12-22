import { invoke } from '@tauri-apps/api/core';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
}

export function installTauriElectronShim() {
  if (!isTauriRuntime() || window.electronAPI) {
    return;
  }

  window.electronAPI = {
    selectFolder: () => invoke('select_folder'),
    selectSshFile: () => invoke('select_ssh_file'),
    openExternalUrl: (url: string) => invoke('open_external_url', { url }),
    openInFolder: (folderPath: string) => invoke('open_in_folder', { folderPath }),
    openInVSCode: (folderPath: string) => invoke('open_in_vscode', { folderPath }),

    getAccounts: () => invoke('get_accounts'),
    saveAccount: (account: unknown) => invoke('save_account', { account }),
    deleteAccount: (accountId: string) => invoke('delete_account', { accountId }),
    setActiveAccount: (accountId: string) => invoke('set_active_account', { accountId }),

    getRecentProjects: () => invoke('get_recent_projects'),
    addRecentProject: (folderPath: string) => invoke('add_recent_project', { folderPath }),
    removeRecentProject: (folderPath: string) => invoke('remove_recent_project', { folderPath }),
    clearRecentProjects: () => invoke('clear_recent_projects'),

    validatePatToken: (token: string) => invoke('validate_pat_token', { token }),
    startDeviceFlow: () => invoke('start_device_flow'),
    pollDeviceToken: (deviceCode: string) => invoke('poll_device_token', { deviceCode }),
    listRepositories: (payload: unknown) => invoke('list_repositories', { payload }),
    deleteRepository: (payload: unknown) => invoke('delete_repository', { payload }),
    checkRepoExists: (payload: unknown) => invoke('check_repo_exists', { payload }),

    getGitStatus: (folderPath: string) => invoke('get_git_status', { folderPath }),
    initGitRepo: (folderPath: string) => invoke('init_git_repo', { folderPath }),
    applyAccountToRepo: (folderPath: string, account: unknown) =>
      invoke('apply_account_to_repo_cmd', { folderPath, account }),
    publishRepo: (options: unknown) => invoke('publish_repo_cmd', { options }),
    unlinkRemote: (payload: unknown) => invoke('unlink_remote_cmd', { payload }),
    addToGitignore: (folderPath: string, patterns: string[]) =>
      invoke('add_to_gitignore_cmd', { folderPath, patterns }),
    syncRemote: (folderPath: string, account?: unknown) =>
      invoke('sync_remote_cmd', { folderPath, account }),
    pullRepo: (options: { folderPath: string; account?: unknown; branchName?: string }) =>
      invoke('pull_repo_cmd', {
        folderPath: options.folderPath,
        account: options.account,
        branchName: options.branchName
      }),
    getBranches: (folderPath: string) => invoke('get_branches_cmd', { folderPath }),
    checkoutBranch: (folderPath: string, branchName: string) =>
      invoke('checkout_branch_cmd', { folderPath, branchName }),
    createBranch: (folderPath: string, branchName: string, checkout?: boolean) =>
      invoke('create_branch_cmd', { folderPath, branchName, checkout }),
    getFileDiff: (folderPath: string, filePath: string, staged?: boolean) =>
      invoke('get_file_diff_cmd', { folderPath, filePath, staged }),
    stageFile: (folderPath: string, filePath: string) =>
      invoke('stage_file_cmd', { folderPath, filePath }),
    unstageFile: (folderPath: string, filePath: string) =>
      invoke('unstage_file_cmd', { folderPath, filePath }),
    stageAll: (folderPath: string) => invoke('stage_all_cmd', { folderPath }),
    unstageAll: (folderPath: string) => invoke('unstage_all_cmd', { folderPath }),
    discardFileChanges: (folderPath: string, filePath: string, isUntracked?: boolean) =>
      invoke('discard_file_changes_cmd', { folderPath, filePath, isUntracked })
  };
}
