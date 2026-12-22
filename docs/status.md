# Project Status

## sw-install

**Last Updated**: 2026-12-22
**Version**: 0.1.0
**Status**: Metadata-Based Binary Resolution

### Overview
Binary installer for softwarewrighter CLI projects. Installs Rust binaries to ~/.local/softwarewrighter/bin.

### Current Phase
**Phase 9: Metadata-Based Binary Resolution - COMPLETE**

### Architecture

Multi-component structure with 10 independent crates:

```
components/
|---- sw-install-core/        # Config, output, errors, format
|---- sw-install-workspace/   # Workspace utilities
|---- sw-install-metadata/    # Binary targets via cargo metadata
|---- sw-install-validation/  # Project validation
|---- sw-install-installer/   # Install/uninstall
|---- sw-install-manage/      # Setup operations
|---- sw-install-list/        # List binaries
|---- sw-install-buildinfo/   # Build info parsing for --check
|---- sw-install-check/       # Update checking against GitHub
+---- sw-install-cli/         # CLI binary
```

### sw-checklist Results

```
Summary: 45 passed, 0 failed, 1 warnings, 0 info
```

The only warning is "Binary Freshness" (expected - binary newer than installed).

### Code Quality Metrics

| Metric | Target | Actual |
|--------|--------|--------|
| Functions per module | <=4 | Pass |
| Modules per crate | <=4 | Pass |
| Lines per function | <=25 | Pass |
| Clippy warnings | 0 | 0 |
| Format issues | 0 | 0 |

### Features

- Install binaries from local Cargo projects
- Support for release and debug builds
- Binary renaming during installation
- Select one or more workspace binaries with repeatable --bin options
- Resolve binary targets via cargo metadata with Cargo.toml fallback
- Uninstall functionality
- Dry-run mode
- Verbose output mode
- List installed binaries with timestamps and sorting
- Check installed binaries for missing updates (--check)
- Build before installing (--build)
- Setup command for first-time PATH configuration
- Project type detection:
  - Simple projects (standard Cargo)
  - Workspace projects (auto-detect binaries)
  - Multi-component projects (no root Cargo.toml)

### Completed Milestones

- [x] Milestone 1: Foundation (docs, project structure)
- [x] Milestone 2: Core Logic (error handling, config, validation)
- [x] Milestone 3: Installation (installer, uninstaller, CLI)
- [x] Milestone 4: Testing (64 tests passing)
- [x] Milestone 5: Release (v0.1.0 quality)
- [x] Milestone 6: List and Setup commands
- [x] Milestone 7: Multi-Component Support
- [x] Milestone 8: sw-standards Refactoring
- [x] Milestone 8.5: --check update verification, --build support
- [x] Milestone 9: Metadata-based binary resolution

### Recent Changes

- 2026-12-22: Binary resolution via cargo metadata (new component
  sw-install-metadata), with Cargo.toml heuristics as fallback. Finds
  src/bin/*.rs binaries and honors CARGO_TARGET_DIR and the project's
  .cargo/config.toml target-dir. Freshness scans the whole workspace, so
  an edited library crate marks dependent binaries outdated. --build
  builds every workspace (component) that has binaries.
- 2026-12-20: --check reports installed binaries that need an update
- 2025-12-04: Refactored to multi-component structure (7 components)
- 2025-12-04: All sw-checklist code quality warnings resolved
- 2025-12-04: Created scripts/build.sh for multi-component builds
- 2025-12-03: Added multi-component project support
- 2025-12-03: Added workspace project support
- 2025-11-28: Added list command with timestamps and sorting

### Build Instructions

```bash
cd sw-install
./scripts/build.sh
# Binary: components/sw-install-cli/target/release/sw-install
```

### Dependencies

```toml
# sw-install-cli
[dependencies]
sw-install-core = { path = "../sw-install-core" }
sw-install-validation = { path = "../sw-install-validation" }
sw-install-installer = { path = "../sw-install-installer" }
sw-install-manage = { path = "../sw-install-manage" }
sw-install-list = { path = "../sw-install-list" }
sw-install-check = { path = "../sw-install-check" }
clap = { version = "4.5", features = ["derive"] }

[dev-dependencies]
tempfile = "3.0"
serial_test = "3.0"
```

Note: sw-install-metadata depends on serde_json (1.0) to parse cargo
metadata; see components/*/Cargo.toml for full details.

### Known Issues

None

### Blockers

None

### Next Steps

Project complete. Future enhancements:
1. Cross-platform testing
2. Binary checksum verification
