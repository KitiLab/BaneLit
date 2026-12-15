# Releasing BaneLit

## Signing Keys

Releases sign `SHA256SUMS` with **minisign**:
- Public key (committed): `minisign.pub` (`RWTqxBkPj/ULpKn0pS3oug1oUPbSAD8MgrbrYwU+zEqRzaf6uM1TrjWU`)
- Secret key (GitHub Actions secret): `MINISIGN_SECRET_KEY` (never committed)

## Tagging a Release or Prerelease

1. Ensure `main` CI is green (`cargo fmt --check`, `clippy`, `cargo test`, `--features cjk`, `--features font-all`, `go test ./...`, `fuzz`).
2. Tag and push a version tag (`vX.Y.Z` for stable, or `vX.Y.Z-beta.N` / `vX.Y.Z-rc.N` for a prerelease):
   ```sh
   git tag v0.9.0-beta.1
   git push origin v0.9.0-beta.1
   ```
3. `.github/workflows/release.yml` builds:
   - `banelit` CLI + `banelit-runtime` for `darwin-arm64`, `darwin-amd64`, `linux-amd64`, `linux-arm64`, `windows-amd64`
   - `.tar.gz` / `.zip` archives with `bin/`, `fonts/`, `LICENSE-MIT`, `LICENSE-APACHE`, `README.md`, `minisign.pub`
   - Standalone `banelit-runtime-<os>-<arch>` binaries for `banelit build --target <os-arch>`
   - `SHA256SUMS` + `SHA256SUMS.minisig`
   - Marks the GitHub Release as `--prerelease` automatically whenever the tag contains `-`.

## Verifying & Installing

- macOS / Linux:
  ```sh
  curl -fsSL https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.sh | sh
  ```
- Windows (PowerShell):
  ```powershell
  irm https://raw.githubusercontent.com/KitiLab/BaneLit/main/install.ps1 | iex
  ```
- Pin a version with `BANELIT_VERSION=v0.9.0-beta.1`.
- Uninstall with `banelit uninstall`, `sh install.sh --uninstall`, or `.\install.ps1 -Uninstall`.

### Installer Environment Variables

- `BANELIT_VERSION`: install a specific tag (default: latest release/prerelease from `releases.atom`, without GitHub API rate limits).
- `BANELIT_VERIFY`: set to `strict` to require `minisign` signature verification (default `auto` verifies `SHA256SUMS.minisig` when `minisign` is installed and falls back to HTTPS `SHA256SUMS` verification with a warning when `minisign` is missing).
- `BANELIT_UNINSTALL=1`: remove `~/.banelit`.
- `BANELIT_RELEASE_BASE_URL`: override release download base URL (for mirrors or offline testing).
