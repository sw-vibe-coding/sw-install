# Architecture

## sw-install

### Overview
sw-install is a command-line tool that installs compiled Rust binaries from local Cargo projects into a user-specific installation directory.

### Multi-Component Architecture

The project is organized as a multi-component structure with 7 independent crates, each with its own Cargo.toml and target directory. This follows sw-standards for cognitive load management (Miller's Law).

```
sw-install/
|---- components/
|   |---- sw-install-core/        # Core types: config, output, errors, utilities
|   |---- sw-install-workspace/   # Cargo workspace utilities
|   |---- sw-install-metadata/    # Binary targets via cargo metadata
|   |---- sw-install-validation/  # Project validation and binary detection
|   |---- sw-install-installer/   # Install and uninstall operations
|   |---- sw-install-manage/      # Setup operations
|   |---- sw-install-list/        # List installed binaries
|   |---- sw-install-buildinfo/   # Read build info (repo, commit, time) from --version
|   |---- sw-install-check/       # Check installed binaries for missing updates
|   +---- sw-install-cli/         # CLI binary (main entry point)
|---- scripts/
|   +---- build.sh                # Builds all components in dependency order
+---- docs/
```

### Component Dependency Graph

```
                    sw-install-cli
                    /     |     \     \
                   /      |      \     \
                  v       v       v     v
        sw-install-   sw-install-  sw-install-  sw-install-
         validation    installer     manage       list
              |            |           |            |
              v            v           v            v
        sw-install-   sw-install-  sw-install-  sw-install-
         workspace       core        core         core
              |
              v
        sw-install-core
```

### Component Details

#### sw-install-core (4 modules)
Core types shared across all components:
- `config.rs` - InstallConfig struct with path computations
- `output.rs` - NormalOutput for user feedback
- `format.rs` - Time formatting utilities (format_time_ago)
- `lib.rs` - InstallError enum, Result type, re-exports

#### sw-install-workspace (1 module)
Cargo workspace utilities:
- `lib.rs` - find_workspace_binaries, expand_member_paths, extract_binaries_from_member

#### sw-install-metadata (3 modules)
Resolve binary targets with `cargo metadata` (no sw-install dependencies):
- `run.rs` - Run `cargo metadata --no-deps` from the manifest's directory
- `parse.rs` - Workspace members' `bin` targets, paths under the active target dir
- `lib.rs` - BinaryTarget, CargoBins, load

Design rationale:
- Cargo's own view is authoritative: it includes `src/bin/*.rs`
  auto-discovery, workspace membership, and the active target directory
  (`CARGO_TARGET_DIR`, `.cargo/config.toml`), which hand-parsing
  Cargo.toml cannot know.
- cargo runs from the project's directory, because Cargo finds
  `.cargo/config.toml` from its working directory, not from the manifest.
- `--no-deps` needs no dependency resolution and so no network.
- Any failure returns `None`, and validation falls back to the Cargo.toml
  heuristics, so installs still work where cargo is missing.

#### sw-install-validation (5 modules)
Project validation and binary detection:
- `metadata.rs` - Validation via sw-install-metadata (preferred path); build dirs for --build
- `detect.rs` - Project type detection (Simple, Workspace, MultiComponent)
- `extract.rs` - Binary name extraction from Cargo.toml
- `source.rs` - Source binary validation and freshness checking (scans the workspace root)
- `lib.rs` - Validator struct, ValidationResult

#### sw-install-installer (4 modules)
Install and uninstall operations:
- `install.rs` - Installer struct for binary installation
- `uninstall.rs` - Uninstaller struct for binary removal
- `paths.rs` - Path utilities for destination directories
- `lib.rs` - Re-exports

#### sw-install-manage (3 modules)
Setup operations:
- `setup.rs` - Setup struct for first-time configuration
- `shell.rs` - Shell configuration detection and PATH setup
- `lib.rs` - Re-exports

#### sw-install-list (4 modules)
List installed binaries:
- `list.rs` - Lister struct for listing binaries
- `binaries.rs` - Binary collection and directory utilities
- `sort.rs` - SortOrder enum and parsing
- `lib.rs` - Re-exports

#### sw-install-buildinfo (5 modules)
Read build metadata from installed binaries (no sw-install dependencies):
- `probe.rs` - Run `<binary> --version` with a timeout, stdin closed
- `parse.rs` - Parse `Repository:`, `Commit:`, `Timestamp:` lines (key aliases)
- `time.rs` - Parse build timestamps (RFC 3339, `%z` offsets, naive, epoch)
- `repo.rs` - RepoId and GitHub URL recognition (https, ssh, .git)
- `lib.rs` - BuildInfo, read_build_info

#### sw-install-check (5 modules)
Check installed binaries for missing updates:
- `check.rs` - Checker: probe binaries, dedupe repos, look up, evaluate (bounded parallelism)
- `github.rs` - CommitSource trait; GitHubApi via `gh api`, falling back to `curl`
- `status.rs` - Status enum and the pure update rule (evaluate, classify)
- `report.rs` - Output and Summary counts
- `lib.rs` - Re-exports

Update rule (`status::evaluate`), in order:
1. Installed commit matches the default branch head (prefix match): OK
2. Build timestamp earlier than the head's committer date: UPDATE
3. Built later, but from a different commit: SHA-DIFF
4. Built later, no commit recorded: OK (by date)
5. Neither commit nor timestamp: UNKNOWN

Design rationale:
- Build info comes from `--version`, the convention softwarewrighter tools
  already follow, so nothing extra is recorded at install time and binaries
  installed by hand are checked too.
- GitHub is reached through `gh`/`curl` rather than an HTTP crate: auth,
  proxies and TLS trust stay in tools the user already configured, and
  private repositories work through `gh auth`. A curl token is passed on
  stdin, never argv.
- The committer date is used, not the author date: it is when a change
  landed on the branch (rebases and merges move it forward).
- Each repository is fetched once, which matters for workspaces that install
  several binaries and for the unauthenticated rate limit (60/hour).
- Every per-binary failure becomes an explained UNKNOWN; only a missing
  install directory is an error. The exit code is 0 either way.
- `CommitSource` is a trait so the end-to-end test runs without network.

#### sw-install-cli (5 modules)
CLI binary entry point:
- `main.rs` - Entry point, CLI parsing, dispatch
- `install.rs` - Install command handler
- `manage.rs` - Setup, list, check, uninstall command handlers
- `version.rs` - Version information display
- `help.txt` - Extended help text

### High-Level Data Flow

```
+-----------------------------------------------------------------+
|                   CLI Interface (sw-install-cli)                |
|              (clap argument parser + dispatch)                  |
+------------------+------------------------------------------------+
                 |
                 v
+-----------------------------------------------------------------+
|               Configuration Layer (sw-install-core)             |
|  - Parse arguments                                              |
|  - Build InstallConfig                                          |
|  - Create NormalOutput                                          |
+------------------+------------------------------------------------+
                 |
                 v
+-----------------------------------------------------------------+
|            Validation Layer (sw-install-validation)             |
|  - Detect project type (Simple/Workspace/MultiComponent)        |
|  - Extract binary name from Cargo.toml                          |
|  - Verify source binary exists and is fresh                     |
+------------------+------------------------------------------------+
                 |
                 v
+-----------------------------------------------------------------+
|            Installation Layer (sw-install-installer)            |
|  - Create destination directory                                 |
|  - Copy binary                                                  |
|  - Set executable permissions                                   |
+-------------------------------------------------------------------+
```

### Project Type Detection

The validator automatically detects three project structures:

1. **Simple Project** - Standard Cargo project with root Cargo.toml and package section
2. **Workspace Project** - Cargo workspace with members array, auto-detects binaries
3. **Multi-Component** - No root Cargo.toml, scans components/ directory for workspace crates

### Error Handling
- Use `Result<T, InstallError>` throughout
- InstallError enum covers all error cases:
  - ProjectNotFound, NotADirectory
  - CargoTomlNotFound, CargoTomlParse
  - BinaryNameNotFound, BinaryNotFound, BinaryOutdated
  - BinaryNotInstalled, InstallDirNotFound
  - InvalidBinaryName, HomeNotFound
  - NoOperationSpecified, Io

### sw-standards Compliance

The codebase follows sw-checklist standards:
- Functions per module: 4 or fewer (warning threshold)
- Modules per crate: 4 or fewer (warning threshold)
- Lines per function: 25 or fewer (warning threshold)
- Components: Independent crates with own Cargo.toml

Current status: **45 checks passed, 0 failed, 0 code quality warnings**

### Dependencies

**Runtime:**
- clap - CLI argument parsing with derive macros
- toml - Parse Cargo.toml to extract binary name
- thiserror - Error handling
- chrono - Parse and display build and commit timestamps (check)
- serde_json - Parse GitHub API responses (check)

**External tools (check only, optional):**
- gh - GitHub CLI, preferred for API calls (auth, private repos)
- curl - Fallback for API calls

**Dev:**
- tempfile - Temporary directories for tests
- serial_test - Test isolation

### Platform Considerations
- **Target platform**: Unix-like systems (macOS, Linux)
- **File paths**: Use PathBuf for cross-platform compatibility
- **Permissions**: Unix-specific chmod operations
- **Home directory**: Use std::env::var("HOME") with fallback

### Security Considerations
- Validate all user inputs (paths, names)
- Prevent path traversal attacks
- Check file permissions before overwriting
- No privilege escalation required
- Operate only in user-owned directories
