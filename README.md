<p align="center">
  <img src="assets/wolfbasic-banner.png" alt="Wolf Basic Studio — VB6-Compatible IDE, Compiler & Native Rust Runtime" width="760">
</p>

# Wolf Basic

[![Website](https://img.shields.io/badge/Website-wolfbasic.com-DC2626)](https://wolfbasic.com)
[![CI](https://github.com/intelligentwolf/wolfbasic/actions/workflows/ci.yml/badge.svg)](https://github.com/intelligentwolf/wolfbasic/actions/workflows/ci.yml)
[![Latest Release](https://img.shields.io/github/v/release/intelligentwolf/wolfbasic)](https://github.com/intelligentwolf/wolfbasic/releases/latest)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-blue)](https://wolfbasic.com/download/)
[![License](https://img.shields.io/badge/License-GPL--3.0%20%7C%20MIT%2FApache--2.0-orange)](#license--copyright)
[![Discord](https://img.shields.io/badge/Discord-Join%20Community-5865F2?logo=discord&logoColor=white)](https://discord.gg/afhaqhJ9kE)
[![Sponsor IntelligentWolf](https://img.shields.io/badge/Sponsor-IntelligentWolf-ea4aaa?logo=githubsponsors)](https://github.com/sponsors/intelligentwolf)

<p>
  <strong><a href="https://wolfbasic.com">Official Website (wolfbasic.com)</a></strong> &middot;
  <strong><a href="https://wolfbasic.com/download/">Downloads &amp; Linux Repos</a></strong> &middot;
  <strong><a href="https://wolfbasic.com/features/">Features &amp; Docs</a></strong> &middot;
  <strong><a href="https://discord.gg/afhaqhJ9kE">Join Discord Community</a></strong> &middot;
  <strong><a href="https://github.com/sponsors/intelligentwolf">GitHub Sponsors</a></strong>
</p>

**Wolf Basic** is a VB6-compatible visual IDE (**Wolf Basic Studio**), compiler, pure-Rust bytecode VM, native UI runtime, and standalone executable packer built by **[IntelligentWolf Ltd](https://wolf.uk.com)**.

Write classic `.vbp` projects, `.frm` visual forms, `.bas` standard modules, and `.cls` class modules with full event-driven programming, data binding, networking, and desktop UI controls — compiled and executed natively on Windows, macOS (Apple Silicon & Intel), and Linux via Rust.

---

## Highlights & Features

- **Visual Form Designer IDE (`wb-ide` / Wolf Basic Studio)**
  - Drag-and-drop **Toolbox** with classic controls, grids, common views, network controls, and data controls
  - Categorized & A–Z **Properties | Events** inspector with search filter, typed dropdowns, RGB/system color pickers, `BeginProperty Font` round-tripping, and `DataSource` picker
  - Integrated **Code Editor** with context-aware **Autocomplete (`Ctrl+Space`)**, **Cut / Copy / Paste / Select All**, and double-click event handler generation (`Private Sub ctrl_Event(...)`)
  - **Project Explorer** (Forms, Modules `.bas`, Classes `.cls`), **Recent Projects** history, and **Project Properties** startup selector (`Form` or `Sub Main`)
  - Live **Immediate Window** (`? expr` evaluation during runtime), **Run / Stop (`F5` / `Shift+F5`)**, **Make Exe** binary packager, **Undo / Redo**, **Save Project (`Ctrl+S`)** & **File -> Exit** unsaved-changes confirmation, and built-in **Help (`F1`)** / **About** dialog

- **VB6-Compatible Language, Modules & Classes**
  - Parses and compiles `.vbp`, `.frm`, `.bas`, and `.cls` files (including CP1252 and UTF-8 sources)
  - Standard Modules (`.bas`) with `Public` procedures, qualified `Module.Proc` calls, and `Sub Main` startup
  - **Console Applications (`Type=Console`)** with zero GUI windows, a **New Project** template selector (`Sub Main` starter reading `Command$` / `Console.Arg` / `Environ$` / `Console.Env`), **hidden component forms (`frmConsole`, `Visible = False`)** for `VB.Timer`, `VB.Data`, `Inet`, and `Winsock` with automatic headless event pumping, terminal `Console.WriteLine` / `Console.ReadLine` / `Console.WriteError`, process `Console.ExitCode` / `Console.Quit`, and an interactive bottom **Console** tab inside Wolf Basic Studio
  - Class Modules (`.cls`) with `Property Get` / `Property Let` / `Property Set`, `Class_Initialize`, and deterministic `Class_Terminate`
  - Custom events (`Public Event ...`, `RaiseEvent ...`) and multicast `WithEvents` event sinks
  - Control arrays (`Index As Integer`), default control properties, `On Error` / `Err` handling, and VB6 file I/O

- **Controls, WebBrowser, Wolf.* Enterprise Suite, Grids & Networking**
  - Standard controls: `Form`, `Label`, `TextBox`, `CommandButton`, `CheckBox`, `OptionButton`, `Frame`, `ListBox`, `ComboBox`, `HScrollBar`, `VScrollBar`, `Timer`, `PictureBox`, `Image`, `Shape`, `Line`
  - Rich UI & data controls: `MSFlexGrid`, `DataGrid`, `ListView`, `TreeView`, `TabStrip`, `StatusBar`, `ProgressBar`, `Slider`, `CommonDialog` (`ShowOpen` / `ShowSave`)
  - **Internet `WebBrowser` (`SHDocVwCtl.WebBrowser`)**: Pure-Rust HTTPS/TLS 1.3 internet navigation (`http://`, `https://`, `file://`, `data:`, `about:wolfbasic`), HTML5 layout, async inline image decoding, interactive forms & clickable links, session history (`GoBack` / `GoForward`), `Document` DOM (`Title`, `Body`, `Links`, `Images`, `GetElementById`, `Open` / `Write` / `Close`), and VB6 events (`BeforeNavigate2` with `Cancel`, `DocumentComplete`, `NavigateComplete2`, `ProgressChange`, `TitleChange`, `StatusTextChange`, `CommandStateChange`, `NewWindow2`, `NavigateError`)
  - **`Wolf.*` Native Enterprise Component Suite**: 18 pure-Rust enterprise classes supporting early binding (`Dim http As New WolfHttp` / `Dim c As New Wolf.Crypt`) and late binding (`Set jwt = CreateObject("Wolf.Jwt")`): `WolfGlobal`, `WolfHttp`, `WolfHttpRequest`, `WolfHttpResponse`, `WolfJsonObject`, `WolfJsonArray`, `WolfCrypt` (AES-128/192/256 CBC & ECB, SHA-256/384/512/1, MD5, HMAC, CSPRNG, Base64/Hex), `WolfJwt` (HS256/384/512), `WolfZip` / `WolfZipEntry`, `WolfGzip`, `WolfFtp` (FTP & Explicit/Implicit FTPS), `WolfMailMan` / `WolfEmail` (SMTP / SMTPS / STARTTLS + RFC 5322 MIME attachments), `WolfXml`, `WolfCsv`, `WolfStringBuilder`, and `WolfBinData`
  - Network controls: `Inet` (HTTP / HTTPS requests & async execute) and `Winsock` (TCP / UDP sockets, server listen/accept, client connect, `DataArrival`)

- **Data Source Control (`VB.Data` / `Adodc`) & Two-Way Data Binding**
  - Supported backends:
    - **SQLite** (`:memory:`, `.db`, `.sqlite`, `.sqlite3`, `sqlite://...`) via bundled `rusqlite`
    - **MariaDB / MySQL** (`mariadb://user:pass@host:3306/db`, `mysql://...`, or `Server=...;Port=...;Database=...;Uid=...;Pwd=...`)
    - **HTTP / JSON REST APIs** (`http://...` / `https://...` with configurable `Headers`, nested `RecordSource` JSON dot-paths, and `GET`/`POST`/`PUT`/`DELETE` mapping)
    - **Local `.json` and `.csv` files** with two-way edit and save persistence
  - Two-way binding via `DataSource` and `DataField` on `TextBox`, `Label`, `CheckBox`, `OptionButton`, `ComboBox`, scroll/slider/progress controls, and `MSDataGridLib.DataGrid`
  - Recordset API: `Refresh`, `Execute` / `ExecuteSql`, `UpdateRecord`, `UpdateControls`, `MoveFirst`, `MovePrevious`, `MoveNext`, `MoveLast`, `AddNew`, `Edit`, `Update`, `CancelUpdate`, `Delete`, `Requery`, `FindFirst`, `Fields`, `!Field` bang syntax (`rs!name`), `BOF`, `EOF`, `NoMatch`, `RecordCount`, `AbsolutePosition`, `EditMode`, `Bookmark`

- **Standalone Native Executables**
  - Package any `.vbp` or `.bas` project into a self-contained native binary using `./wolfbasic build` or **File -> Make Exe** in the IDE

---

## Download & Install (Windows, macOS & Linux)

Installers, native Linux packages, portable archives, [`SHA256SUMS`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/SHA256SUMS), keyless OIDC **Sigstore `cosign` signature bundles** (`.cosign.bundle`), and **SLSA v1.0 build provenance attestations** (`gh attestation verify`) are published on **[GitHub Releases](https://github.com/intelligentwolf/wolfbasic/releases/latest)** and **[wolfbasic.com](https://wolfbasic.com/)**:

| Platform | Package | Download | Notes |
| :--- | :--- | :--- | :--- |
| **Windows (`x86_64`)** | Setup Installer | [`WolfBasic-0.5.1-windows-x86_64-Setup.exe`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/WolfBasic-0.5.1-windows-x86_64-Setup.exe) | NSIS installer (Start Menu, `.vbp` association, optional PATH, uninstaller) |
| **Windows (`x86_64`)** | Portable Zip | [`wolfbasic-0.5.1-windows-x86_64.zip`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/wolfbasic-0.5.1-windows-x86_64.zip) | Extract and run `wolfbasic.cmd` or `wb-ide.exe` |
| **macOS Silicon (`arm64`)** | App Bundle `.dmg` | [`WolfBasic-0.5.1-macos-aarch64.dmg`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/WolfBasic-0.5.1-macos-aarch64.dmg) | Drag `Wolf Basic Studio.app` to Applications |
| **macOS Intel (`x86_64`)** | App Bundle `.dmg` | [`WolfBasic-0.5.1-macos-x86_64.dmg`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/WolfBasic-0.5.1-macos-x86_64.dmg) | Drag `Wolf Basic Studio.app` to Applications |
| **Linux (`x86_64`)** | Signed Repo | [`https://wolfbasic.com/linux/setup.sh`](https://wolfbasic.com/linux/setup.sh) | APT (Debian/Ubuntu), DNF (Fedora/RHEL), Zypper (openSUSE), Pacman (Arch) |
| **Debian / Ubuntu (`amd64`)** | `.deb` Package | [`wolfbasic_0.5.1_amd64.deb`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/wolfbasic_0.5.1_amd64.deb) | Installs `/opt/wolfbasic`, `/usr/bin/{wolfbasic,wb}`, desktop icon |
| **Fedora / RHEL (`x86_64`)** | `.rpm` Package | [`wolfbasic-0.5.1-1.x86_64.rpm`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/wolfbasic-0.5.1-1.x86_64.rpm) | Installs `/opt/wolfbasic`, `/usr/bin/{wolfbasic,wb}`, desktop icon |
| **Arch Linux (`x86_64`)** | `.pkg.tar.zst` | [`wolfbasic-0.5.1-1-x86_64.pkg.tar.zst`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/wolfbasic-0.5.1-1-x86_64.pkg.tar.zst) | Installs `/opt/wolfbasic`, `/usr/bin/{wolfbasic,wb}`, desktop icon |
| **Linux (`x86_64`)** | Portable Tarball | [`wolfbasic-0.5.1-linux-x86_64.tar.gz`](https://github.com/intelligentwolf/wolfbasic/releases/latest/download/wolfbasic-0.5.1-linux-x86_64.tar.gz) | Extract and run `./wolfbasic` |

### Platform Quick Launch

- **Linux (Recommended — Signed System Package Repository)** — Debian, Ubuntu, Mint, Fedora, RHEL/Rocky/Alma, openSUSE, Arch, Manjaro:
  ```bash
  sudo bash -c "$(curl -fsSL https://wolfbasic.com/linux/setup.sh)"
  wolfbasic
  ```
  Or install directly from a downloaded tarball:
  ```bash
  tar -xzf wolfbasic-0.5.1-linux-x86_64.tar.gz
  cd wolfbasic-0.5.1-linux-x86_64
  ./wolfbasic
  ```
- **Windows** — Run `WolfBasic-0.5.1-windows-x86_64-Setup.exe` (adds Start Menu shortcuts, optional `PATH`, `.vbp` association, and `Uninstall.exe`), or extract `wolfbasic-0.5.1-windows-x86_64.zip`:
  ```bat
  wb check examples\data_binding_demo\DataDemo.vbp
  wb build examples\data_binding_demo\DataDemo.vbp -o DataDemo.exe
  ```
- **macOS** — Open `WolfBasic-0.5.1-macos-aarch64.dmg` (Apple Silicon) or `WolfBasic-0.5.1-macos-x86_64.dmg` (Intel) and drag **Wolf Basic Studio.app** to **Applications**. Since releases use ad-hoc signing rather than Apple notarization, clear quarantine on first launch:
  ```bash
  xattr -dr com.apple.quarantine "/Applications/Wolf Basic Studio.app"
  open "/Applications/Wolf Basic Studio.app"
  ```

### Verifying Release Signatures & Provenance

- **Linux Package Repositories (`https://wolfbasic.com/linux/`)** — GPG-signed with key `D8EF1BDF3436E55C68BB90EA23B4CD5A2BF961F4` ([`wolfbasic-archive-key.asc`](https://wolfbasic.com/linux/wolfbasic-archive-key.asc)):
  - **APT:** `InRelease` + `Release.gpg` (`Signed-By: /etc/apt/keyrings/wolfbasic.gpg`)
  - **RPM (DNF / Zypper):** `rpmsign`-signed `.rpm` packages + `repodata/repomd.xml.asc` & `repomd.xml.key` (`gpgcheck=1`, `repo_gpgcheck=1`)
  - **Pacman & AUR:** Detached `.pkg.tar.zst.sig` + signed `wolfbasic.db.sig` (`SigLevel = Required DatabaseRequired`), plus signed [`wolfbasic-bin.tar.gz`](https://wolfbasic.com/linux/aur/wolfbasic-bin.tar.gz) (`.sig`)
- **GitHub Release Artifacts** — Every installer and archive is signed via **Sigstore `cosign` keyless OIDC** and ships with a **SLSA v1.0 build provenance** attestation:
  ```bash
  sha256sum -c SHA256SUMS --ignore-missing
  gh attestation verify <file> --repo intelligentwolf/wolfbasic
  cosign verify-blob \
    --bundle <file>.cosign.bundle \
    --certificate-identity-regexp 'https://github.com/intelligentwolf/wolfbasic/\.github/workflows/release\.yml@.*' \
    --certificate-oidc-issuer 'https://token.actions.githubusercontent.com' \
    <file>
  ```

---

## Build from Source

### Prerequisites

- [Rust toolchain](https://rustup.rs/) **1.95+** (Rust edition `2024`)
- **Windows & macOS:** Zero external OpenSSL or SQLite system libraries required (`rusqlite` bundles SQLite and `mysql`/`ureq` use pure-Rust `rustls`)
- **Linux (Ubuntu / Debian):** Install desktop/graphics headers before building:
  ```bash
  sudo apt-get update
  sudo apt-get install -y libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev pkg-config
  ```

### Run with `wolfbasic`

From the repository root:

```bash
# Launch Wolf Basic Studio IDE (auto-builds release binaries if needed)
./wolfbasic

# Scaffold a new Console (no windows) or Windowed project
./wolfbasic new MyTool --console

# Open an existing VB6-compatible project directly in the IDE
./wolfbasic examples/data_binding_demo/DataDemo.vbp

# Rebuild release binaries cleanly and launch
./wolfbasic --rebuild

# Validate syntax and compile a project or module
./wolfbasic check examples/events_demo/EventsDemo.vbp

# Run a project natively or headlessly
./wolfbasic run examples/calculator/Calculator.vbp
./wolfbasic run examples/events_demo/EventsDemo.vbp --headless

# Pack a standalone native executable
./wolfbasic build examples/data_binding_demo/DataDemo.vbp -o ./DataDemo
./DataDemo

# Version & CLI help
./wolfbasic --version
./wolfbasic --help
```

### Build & Test via Cargo

```bash
cargo build --workspace
cargo test --workspace
```

---

## Examples

| Example | Description |
| :--- | :--- |
| [Hello World](examples/hello_world/Hello.vbp) | Minimal single-form starter application |
| [Calculator](examples/calculator/Calculator.vbp) | Form + `.bas` module multi-button desktop calculator |
| [Events & WithEvents Demo](examples/events_demo/EventsDemo.vbp) | Keyboard (`KeyPreview`), `Validate`, `QueryUnload`, `.bas` modules, and `.cls` custom `WithEvents` |
| [Grids, Views & Network Demo](examples/net_grid_demo/NetGridDemo.vbp) | `MSFlexGrid`, `DataGrid`, `ListView`, `TreeView`, `TabStrip`, `StatusBar`, `ProgressBar`, `CommonDialog` |
| [Data Binding Demo](examples/data_binding_demo/DataDemo.vbp) | `VB.Data` control with SQLite CRUD, bound `DataGrid`, `TextBox`, and `CheckBox` |
| [Console Hello](examples/console_hello/ConsoleHello.vbp) | Windowless Console app (`Type=Console`) reading `Console.Arg` / `Console.ReadLine` and `Command$` |
| [Console Log Analyzer](examples/console_log_analyzer/LogAnalyzer.vbp) | Windowless CLI log analyzer using `.cls` class, VB6 file I/O, `Console.WriteError`, and `ExitCode` |
| [Console Task Manager](examples/console_task_cli/TaskCli.vbp) | CLI + interactive REPL task manager with `.cls` persistence (`add`, `list`, `done`, `clear`) |
| [Console Heartbeat Service](examples/console_timer_service/HeartbeatService.vbp) | Windowless Console service using hidden `frmConsole` (`VB.Timer` + `VB.Data` SQLite), CLI args & env vars |
| [WolfPad Text Editor](examples/notepad_editor/WolfPad.vbp) | Desktop multi-line text editor with Open/Save `CommonDialog`, Find, live `StatusBar` stats & `QueryUnload` |
| [Unit Converter](examples/unit_converter/UnitConverter.vbp) | Multi-category unit converter (Length, Temperature, Weight, Data Storage) with `ComboBox` & `ListBox` history |
| [WolfBrowser Internet Browser](examples/web_browser/WolfBrowser.vbp) | Interactive `SHDocVwCtl.WebBrowser` internet browser with `BeforeNavigate2` URL filter, `ProgressChange`, and `Document` DOM inspector |
| [Wolf.* Enterprise Suite Demo](examples/wolfkit_demo/WolfKitDemo.vbp) | Windowless showcase of `WolfJsonObject`, `Wolf.Crypt` AES-256 & SHA-256, `CreateObject("Wolf.Jwt")` HS256, `WolfCsv`, and `WolfXml` |

---

## Workspace Architecture

| Crate | Purpose |
| :--- | :--- |
| [`wb-syntax`](crates/wb-syntax) | Lexer, recursive-descent VB6 parser, AST, CP1252/UTF-8 decoder, `.vbp` / `.frm` serializers, and control event catalog |
| [`wb-compiler`](crates/wb-compiler) | Bytecode compiler and VB6 built-in constants/diagnostics |
| [`wb-runtime`](crates/wb-runtime) | Pure-Rust bytecode VM, form/class lifecycle, events/`WithEvents`, stdlib, networking (`Inet`/`Winsock`), and data backends (SQLite, MariaDB, REST, JSON, CSV) |
| [`wb-ui`](crates/wb-ui) | Shared `egui` control renderers, icon set, theme, and native runtime window session |
| [`wb-stub`](crates/wb-stub) | Standalone executable runtime stub appended with compiled bytecode bundles |
| [`wb-cli`](crates/wb-cli) | `wb` command-line tool (`check`, `run`, `build`) |
| [`wb-ide`](crates/wb-ide) | **Wolf Basic Studio** visual IDE (Form Designer, Toolbox, Inspector, Code Editor, Immediate Window, Help) |

---

## About IntelligentWolf Ltd

**IntelligentWolf Ltd** is a UK software engineering company based in Watford, United Kingdom:

> **IntelligentWolf Ltd**  
> Oak House, Reeds Crescent, Watford WD24 4QP, United Kingdom  
> Web: [https://intelligentwolf.com](https://intelligentwolf.com) · Dev: [https://wolf.uk.com](https://wolf.uk.com) · Wolf Basic: [https://wolfbasic.com](https://wolfbasic.com) · Discord: [discord.gg/afhaqhJ9kE](https://discord.gg/afhaqhJ9kE) · GitHub: [@intelligentwolf](https://github.com/intelligentwolf)

We build AI business platforms, high-performance native infrastructure, developer tooling, and connected 3D online experiences in Rust, C++, and modern web technologies:

- **[IntelligentWolf.com](https://intelligentwolf.com)** — A floor of AI staff — and a manager called Alex — running the back office of your business (leads, enquiries, WolfPhone call answering, CRM, invoicing, social media, Design Studio, and Build Studio), where nothing goes out without your yes.
- **[WolfStack](https://wolfstack.org)** ([GitHub](https://github.com/intelligentwolf/WolfStack)) — IntelligentWolf's flagship server management platform and infrastructure control plane.
- **[WolfProxy](https://github.com/intelligentwolf/wolfproxy)** — High-performance reverse proxy and traffic gateway built by the Wolf Software Systems / IntelligentWolf team.
- **[Wolf Territories Grid](https://wolf-grid.com)** & **[WolfViewer](https://github.com/intelligentwolf/wolfviewer)** — A living, free 3D & VR online virtual world powered by our custom desktop engine (**WolfViewer**), featuring playable 3D arcade & parlour games, live Earth weather & settling snow, ocean encounters, railways/ships/space exploration, and Wolf Coins.
- **[Wolf Basic](https://wolfbasic.com)** *(this repository)* — Bringing classic rapid visual application development, forms, classes, data binding, and single-binary compilation to modern Rust desktops and headless servers.

### Commercial VB6-to-Wolf Basic Migration Service

Have legacy VB6 desktop applications or COM/ActiveX line-of-business projects? **IntelligentWolf Ltd** converts legacy VB6 codebases to native cross-platform **Wolf Basic** applications as a commercial engineering service — including codebase auditing, form/class/OCX migration, database & `Wolf.*` enterprise component integration, and verified 64-bit native binary delivery for Windows, macOS, and Linux. Enquire directly at **[https://wolf.uk.com](https://wolf.uk.com)**.

### Community, Website & Support

- **Official Website & Documentation:** **[https://wolfbasic.com](https://wolfbasic.com)** (downloads, signed Linux package repositories, console app guide, and examples)
- **Discord Community:** **[https://discord.gg/afhaqhJ9kE](https://discord.gg/afhaqhJ9kE)** (chat with the team, share `.vbp` projects, ask questions, and suggest features)
- **Sponsor Development:** **[GitHub Sponsors (@intelligentwolf)](https://github.com/sponsors/intelligentwolf)** (also accessible from the **Sponsor** button at the top of this repository)

---

## License & Copyright

Wolf Basic uses a **split license**:

| Component | Crates | License |
| :--- | :--- | :--- |
| **Wolf Basic Studio IDE & CLI** | `wb-ide`, `wb-cli` | **GPL-3.0-or-later** ([`LICENSE`](LICENSE)) |
| **Runtime, UI, Stub & Core Libraries** | `wb-runtime`, `wb-ui`, `wb-stub`, `wb-compiler`, `wb-syntax` | **MIT OR Apache-2.0** ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)) |

> Standalone applications compiled with Wolf Basic (`wb build` / **Make Exe**) link only the `MIT OR Apache-2.0` runtime/stub crates — they carry **no GPL obligations** and can be distributed under any license, including closed-source commercial software.

```text
Copyright (c) 2026 IntelligentWolf Ltd
Oak House, Reeds Crescent, Watford WD24 4QP
```
