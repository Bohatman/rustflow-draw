# Bohat Draw (RustFlow Draw) — 100% Rust 2D & 3D Diagram Studio

[![Live Demo](https://img.shields.io/badge/Live%20Demo-draw.bohat.info-1d4ed8?style=for-the-badge)](https://draw.bohat.info/)
[![32 Templates](https://img.shields.io/badge/Templates-32%20Architectures-0f766e?style=for-the-badge)](https://draw.bohat.info/templates)
[![Public MCP](https://img.shields.io/badge/AI%20MCP-Public%20Endpoint-7c3aed?style=for-the-badge)](https://draw.bohat.info/api/mcp)

![Bohat Draw 2D & 3D Animated Architecture Diagram Studio](apps/studio/assets/og-preview.png)

> **Try it live right now (no signup required):** **https://draw.bohat.info/**  
> **Browse 32 Architecture Templates (53 variants):** **https://draw.bohat.info/templates**

A **100% Rust**, 120 FPS diagramming studio built with `egui`/`eframe` (Native Desktop + WebAssembly) and an `axum` HTTP/WebSocket collaboration server—**zero JS frameworks, 100% offline/airgap-ready**.

### Key Features
- **32 Version-Aware Architecture Templates (53 Variants):** Start from production-ready Kafka (KRaft 4.0 vs ZooKeeper), Confluent (Cloud Kora vs Platform), Red Hat OpenShift (Strimzi), AWS MSK (KRaft vs Serverless), Kubernetes (Gateway API vs Ingress), VPC/VPN/DMZ Networking, CQRS, Saga, Transactional Outbox/CDC, AI RAG, and Medallion Lakehouse — with **configurable `xN` replica instance symbols**.
- **Public AI MCP Server (`https://draw.bohat.info/api/mcp`):** Connect Claude Desktop, Cursor, Windsurf, or OpenClaw to read, draw, and patch diagrams live on your canvas (`get_diagram_catalog`, `read_diagram`, `draw_diagram`, `patch_diagram`, `clear_diagram`).
- **Paste Directly into PowerPoint / Google Slides:** Selecting symbols and pressing `Ctrl+C` copies a crisp **2x transparent PNG** to the OS clipboard while keeping lossless vector paste inside Bohat Draw.
- **Interactive 2D <-> 3D Mode (`Ctrl+3`):** Smoothly switch any diagram between 2D and interactive 3D with orbit/pan/zoom, multi-tier Z-elevation layers, and physical grounded cables.
- **Live Flow Animations & Incident States:** Marching ants, pulse particles, data packets, `IN -> OUT` linked flow rules, and error/warning hit effects, exportable as **Animated GIF**, **2x transparent PNG**, **SVG**, **.drawio XML**, or **Mermaid**.
- **Embeddable & Collaborative:** Realtime WebSocket co-op rooms, clean `?embed=1` iframe mode for Notion/Confluence/blogs, Group/Ungroup (`Ctrl+G`), and a touch-friendly smartphone UI.

### Connect AI Agents via MCP (Zero Setup)
Add to Claude Desktop, Cursor, or Windsurf (see [mcp.json](mcp.json)):
```json
{
  "mcpServers": {
    "bohat-draw": {
      "url": "https://draw.bohat.info/api/mcp"
    }
  }
}
```

- **Targets:** Native Desktop (`bohat-draw`) & WebAssembly (`apps/studio/dist`) across **PC, Mac, Smartphone, and Tablet**
- **100% Rust Architecture:** Zero Node.js, zero JavaScript/TypeScript framework dependencies.

---

## 1. Installation & Running

### Option A: Install via Homebrew (macOS & Linux)
```bash
brew tap Bohatman/tap
brew install bohat-draw
```

Run as a **standalone native desktop application**:
```bash
bohat-draw
```

Run in **Web + Realtime Co-Op server mode** (default port `6129`):
```bash
bohat-draw --server
# Or as a background service:
brew services start bohat-draw
```

### Option B: Build & Run from Source (Rust + Trunk)
```bash
git clone https://github.com/Bohatman/rustflow-draw.git
cd rustflow-draw

# Run native desktop app
cargo run --release -p rustflow-studio

# Or run the Web + WebSocket server (serves prebuilt WASM in apps/studio/dist on http://0.0.0.0:6129)
cargo run --release -p rustflow-studio -- --server

# Rebuild WebAssembly bundle (optional, requires trunk)
cd apps/studio && trunk build --release
```

### Option C: Linux `systemd --user` Background Service
```bash
loginctl enable-linger "$USER"

mkdir -p ~/.config/systemd/user
cp bohat-drawio.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now bohat-drawio
```

### Option D: Airgap / Offline Build (Zero Internet Required)
All workspace crates are vendored in `vendor/` and `.cargo/config.toml` + `apps/studio/Trunk.toml` are preconfigured for offline builds:
```bash
# Build everything offline (desktop + server + WASM bundle)
./scripts/build-airgap.sh all

# Or build individual targets:
./scripts/build-airgap.sh desktop
./scripts/build-airgap.sh server
./scripts/build-airgap.sh web
```
> **WASM note:** Offline `trunk build` requires `wasm-bindgen` (`0.2.130`) in `PATH` or `~/.cache/trunk/wasm-bindgen-0.2.130/` (pre-install it in your airgap image so `trunk` does not try to download it).

---

## 2. Key Features

### Cross-Device Responsive UX (PC, Mac, Smartphone, Tablet)
- **Desktop (PC & Mac):** Full 3-column Platinum studio with virtualized **Symbols & Cloud** left palette, 120fps GPU-tiled canvas with interactive **Minimap**, and **Inspector** right panel. Zero mode-switching navigation: **right-click drag** anywhere to pan (right-click tap opens the context menu), **edge auto-pan** when dragging near viewport borders, and **hold `Space`** (or middle-drag) to pan.
- **Smartphone & Tablet:** Auto-collapses side panels on launch so the canvas gets 100% of the viewport; single-row horizontally scrollable top menubar and toolbar with quick **`Symbols`**, **`Inspector`**, and **`Pan` / `Select`** toggles; 2-finger pinch-to-zoom & pan; 1-finger canvas pan in `Pan` mode; auto-closes the Symbols drawer when tapping a symbol on smartphones.

### Copy Selection / Select All Directly as Picture into PowerPoint & Slides
- Press **`Ctrl/Cmd + A`** (`Select All`) or select any subset of nodes/edges and press **`Ctrl/Cmd + C`** (or click **Copy**):
  - Automatically renders the selection (including all AWS/Azure/GCP vector icons and connecting edges) as a crisp **2x HiDPI PNG picture** on a clean background and places it directly onto the system/browser clipboard.
  - Switch to **PowerPoint, Keynote, Google Slides, Word, or Slack** and press **`Ctrl/Cmd + V`** to paste directly as a picture, or paste inside Bohat Draw to duplicate the selected nodes and edges.

### 170+ Vector Cloud & Diagram Symbols + 3 Left-Panel View Modes
- **Providers & Categories:** 76 AWS services (EC2, Lambda, MSK, Managed Flink, S3, RDS, DynamoDB, Bedrock, VPC, EKS, etc.), 33 Microsoft Azure services, Google Cloud (GCP), Infra & DevOps (Kubernetes, Docker, Terraform, Kafka, Prometheus), Standard Icons, Flowchart & ISO, Network, UML, BPMN, and Wireframes.
- **Filterable Multi-Select Category Box** + quick provider pills (`All | AWS | Azure | GCP | Flow`) + cloud sub-group filter chips (`Compute | Storage | DB | Net | Msg | Data | Sec | Ops | AI`).
- **3 View Modes:**
  - **`Icon`**: 3-column visual icon tiles
  - **`Icon+Name`**: 1-per-row Finder-style list with vector icon, full service name, and subgroup tag
  - **`Name`**: Compact 1-per-row text list

### Smart & Manual Edge Routing + Flow Animations
- **4 Routing Styles:** `Bezier`, `SmoothStep`, `Orthogonal`, and `Straight`.
- **Manual Waypoint Override:** Drag blue midpoint `+` handles on any selected edge to insert custom waypoints; drag amber diamond handles to bend the path; double-click a waypoint or click **`Reset Auto`** in the Inspector / context menu to return to automatic routing.
- **Animated Flows:** `Marching Ants`, `Pulse Particles`, or `Static` lines with customizable arrowheads and curved `Along Path` labels.

---

## 3. Repository Structure

```text
rustflow-draw/
├── Cargo.toml                 # Rust workspace manifest
├── Formula/bohat-draw.rb      # Homebrew formula (native desktop + --server with WASM dist)
├── crates/
│   ├── core/                  # Scene graph, 133 SymbolIcon variants, R-Tree, Undo/Redo, CRDT
│   ├── renderer/              # Bezier/Ortho/Waypoint tessellation, 2x PNG & GIF89a vector rasterizer
│   ├── layout/                # Hierarchical, Force-Directed, Grid, Align/Distribute & Pile layouts
│   ├── io-formats/            # Native JSON, bidirectional .drawio XML, Animated SVG, PNG, GIF, PDF
│   ├── collab-protocol/       # Realtime WebSocket sync & Ownership Duel protocol
│   └── ui-bridge/             # Shared state bindings & 170+ stencil catalog
├── apps/
│   ├── studio/                # 100% Rust egui/eframe Native + WASM studio (with prebuilt apps/studio/dist)
│   ├── server/                # Rust axum HTTP + WebSocket server with Brotli/Gzip compression
│   └── desktop/               # CLI headless/benchmark entry point
└── tests/                     # Visual regression & 10k-node benchmark suites
```
cargo test

# Run SDLC verification script
./scripts/verify-sdlc.sh
```
