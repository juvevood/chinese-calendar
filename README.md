# Chinese Calendar (万年历)

Cross-platform 万年历 desktop app in pure Rust (egui + eframe).

## Build

```
cargo build --release
```

## Run

```
./target/release/chinese-calendar
```

Data is stored under the OS-specific data directory
(Linux: `~/.local/share/chinese-calendar/`,
 macOS: `~/Library/Application Support/chinese-calendar/`,
 Windows: `%APPDATA%\chinese-calendar\`).