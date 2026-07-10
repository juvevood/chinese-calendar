# Chinese Calendar (万年历)

Cross-platform 万年历 desktop app in pure Rust (egui + eframe).

## Build & Run

### Standard Rust Toolchain

On standard Linux/macOS/Windows environments with cargo installed:

#### Build
```bash
cargo build --release
```

#### Run
```bash
./target/release/chinese-calendar
```

> [!NOTE]
> On Linux, the application requires system libraries for windowing and graphics (such as X11, Wayland, libxkbcommon, and OpenGL). If you encounter missing library errors, you may need to install them using your system package manager or use the Nix instructions below.

---

### Nix / NixOS (Recommended for Linux)

If you are using Nix or NixOS, a `flake.nix` is provided to automate library dependencies and runtime path wrapping.

#### Development Environment
To enter a shell containing the correct Rust toolchain and all runtime libraries pre-configured:
```bash
nix develop
```
Inside this shell, you can directly run:
```bash
cargo run
# or
cargo build --release
```

#### Build Package
To build the application as a standalone wrapped package:
```bash
nix build
```
This produces a `./result` symlink. You can run the application with:
```bash
./result/bin/chinese-calendar
```
This binary is automatically wrapped with the correct `LD_LIBRARY_PATH` to prevent graphic library loader panics at runtime.

---

## Data Directories

Data is stored under the OS-specific data directory:
- **Linux**: `~/.local/share/chinese-calendar/`
- **macOS**: `~/Library/Application Support/chinese-calendar/`
- **Windows**: `%APPDATA%\chinese-calendar\`