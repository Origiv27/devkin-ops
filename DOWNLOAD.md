# Download and install DevKin Ops

DevKin Ops is a desktop app for Linux, macOS, and Windows. Official installers are published on the [GitHub Releases](https://github.com/Origiv27/devkin-ops/releases) page when a version tag such as `v0.3.0` is pushed.

Git must be installed on the machine. The desktop app uses the system `git` command for repository work.

## 1. Download the installer

1. Open [https://github.com/Origiv27/devkin-ops/releases](https://github.com/Origiv27/devkin-ops/releases).
2. Choose the latest release.
3. Download the file that matches your operating system:

| System | File to download | Size in `v0.3.0` |
| --- | --- | --- |
| Linux (any distro) | `DevKin.Ops_<version>_amd64.AppImage` | 86.2 MB |
| Debian / Ubuntu | `DevKin.Ops_<version>_amd64.deb` | 7.1 MB |
| macOS Apple Silicon | `DevKin.Ops_<version>_aarch64.dmg` | 7.0 MB |
| Windows | `DevKin.Ops_<version>_x64-setup.exe` | 4.0 MB |

Sizes above are for the current `v0.3.0` release. Later releases may be slightly larger or smaller.

If a release has no installer files yet, build them locally with the steps in [Build from source](#build-from-source).

## 2. Install

### Linux AppImage

```bash
chmod +x DevKin.Ops_0.3.0_amd64.AppImage
./DevKin.Ops_0.3.0_amd64.AppImage
```

Replace `0.3.0` with the version you downloaded.

Linux also needs Git, plus the system WebKitGTK runtime used by the app window.

### Debian / Ubuntu `.deb`

```bash
sudo apt install ./DevKin.Ops_0.3.0_amd64.deb
```

Then launch **DevKin Ops** from the application menu.

### macOS

1. Open the `.dmg`.
2. Drag **DevKin Ops** into **Applications**.
3. Open the app from Applications.

If macOS blocks the app because it is not notarized yet, right-click the app, choose **Open**, then confirm.

The current GitHub Release publishes the Apple Silicon `.dmg`. Intel Macs need a separate Intel build.

### Windows

1. Run `DevKin.Ops_<version>_x64-setup.exe`.
2. Follow the installer prompts.
3. Launch **DevKin Ops** from the Start menu.

If SmartScreen warns about an unrecognized app, choose **More info**, then **Run anyway**.

Windows also needs [Git for Windows](https://git-scm.com/download/win).

## 3. First launch

1. Add a GitHub account with a Personal Access Token or GitHub device login.
2. Select a local project folder.
3. Review Secret Shield warnings before publishing.

Account data is stored locally:

- Linux: `~/.config/devkin-ops`
- macOS: `~/Library/Application Support/devkin-ops`
- Windows: `%APPDATA%\devkin-ops`

Do not copy `gitman_accounts.json` to a shared or public location. It contains access tokens.

## VS Code / Cursor extension

The same workspace is also available as a VS Code or Cursor extension.

To build the extension package from this repository:

```bash
npm install
npm run package:vscode
code --install-extension devkin-ops-0.3.0.vsix
```

The desktop app and the extension share the same local account file.

## Build from source

Use this path when you want a local installer, or when a GitHub Release is not available yet.

Requirements:

- Node.js 20 or newer
- npm 10 or newer
- Rust stable
- Git
- Linux only: WebKitGTK 4.1, GTK 3, Ayatana AppIndicator, librsvg, and `patchelf`

```bash
npm install
npm run dist
```

Installers are written to `src-tauri/target/release/bundle`. Build on the target operating system: Linux packages on Linux, the `.dmg` on macOS, and the Windows setup file on Windows.

## Troubleshooting

- **`git` is not found**: install Git and restart the app.
- **Linux window does not open**: install WebKitGTK 4.1 for your distribution.
- **macOS cannot verify the app**: use right-click → **Open** until signing and notarization are enabled.
- **Windows SmartScreen warning**: use **More info** → **Run anyway** for unsigned preview builds.
