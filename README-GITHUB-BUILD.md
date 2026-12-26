# Build Recelix FPS Pacer on GitHub Actions

1. Create a new GitHub repository.
2. Upload the contents of this project (Cargo.toml, src/, etc.) to the repository root.
3. Keep `.github/workflows/build-windows.yml` in the repository.
4. Open the repository's **Actions** tab.
5. Select **Build Windows EXE**, click **Run workflow**, then **Run workflow**.
6. Wait for the job to finish. Open the successful run and download the `Recelix-FPS-Pacer-Windows-x64` artifact.

The workflow builds on `windows-latest` using the MSVC toolchain and uploads:
`target/release/recelix-fps-pacer.exe`

This creates the GUI executable only. The app's actual FPS limiting still depends on a compatible RTSS installation and `rtss-cli.exe` at runtime. It does not bundle RTSS.
