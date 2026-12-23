#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${1:-all}"

cd "${ROOT_DIR}"

if [[ ! -d "${ROOT_DIR}/vendor" ]]; then
  echo "Error: vendor/ directory not found. Run 'cargo vendor --locked vendor' on an online machine first."
  exit 1
fi

build_desktop() {
  echo "==> Building desktop app (offline, locked)..."
  cargo build --release --offline --locked -p rustflow-desktop -p rustflow-studio
}

build_server() {
  echo "==> Building web server (offline, locked)..."
  cargo build --release --offline --locked -p rustflow-server
}

build_web() {
  echo "==> Building dual WASM web bundles (SIMD128 + baseline fallback, offline, locked)..."
  if ! command -v trunk >/dev/null 2>&1; then
    echo "Error: 'trunk' is not installed in PATH."
    exit 1
  fi
  # Append cached trunk wasm-bindgen binary to PATH if present so --offline finds it
  for d in "${HOME}/.cache/trunk"/wasm-bindgen-*; do
    if [[ -x "${d}/wasm-bindgen" ]]; then
      export PATH="${PATH}:${d}"
    fi
  done
  if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "Error: 'wasm-bindgen' (v0.2.130) not found in PATH or ~/.cache/trunk/."
    echo "Pre-install it in your airgap image (e.g. copy ~/.cache/trunk/wasm-bindgen-0.2.130/wasm-bindgen to /usr/local/bin/)."
    exit 1
  fi

  local STUDIO_DIR="${ROOT_DIR}/apps/studio"
  local DIST_BASE="${STUDIO_DIR}/dist-base"
  local DIST_FINAL="${STUDIO_DIR}/dist"

  echo "  [1/2] Building baseline (non-SIMD) fallback WASM..."
  rm -rf "${DIST_BASE}"
  (cd "${STUDIO_DIR}" && trunk build --release --offline --dist "${DIST_BASE}")

  echo "  [2/2] Building SIMD128 (+simd128) fast WASM..."
  (cd "${STUDIO_DIR}" && CARGO_TARGET_DIR="${ROOT_DIR}/target/wasm-simd" RUSTFLAGS="-C target-feature=+simd128" trunk build --release --offline --dist "${DIST_FINAL}")

  # Copy baseline fallback JS + WASM into final dist and wire runtime SIMD feature-detection loader
  python3 - "${DIST_BASE}" "${DIST_FINAL}" <<'PY'
import glob, os, re, shutil, sys

dist_base, dist_final = sys.argv[1], sys.argv[2]

base_js = sorted(glob.glob(os.path.join(dist_base, "bohat-draw-*.js")))
base_wasm = sorted(glob.glob(os.path.join(dist_base, "bohat-draw-*_bg.wasm")))
simd_js = sorted(glob.glob(os.path.join(dist_final, "bohat-draw-*.js")))
simd_wasm = sorted(glob.glob(os.path.join(dist_final, "bohat-draw-*_bg.wasm")))

if not (base_js and base_wasm and simd_js and simd_wasm):
    raise SystemExit("Error: missing generated JS/WASM artifacts for dual SIMD build")

base_js_name = os.path.basename(base_js[0])
base_wasm_name = os.path.basename(base_wasm[0])
simd_js_name = os.path.basename(simd_js[0])
simd_wasm_name = os.path.basename(simd_wasm[0])

# Ensure distinct filenames if hashes ever collided (shouldn't happen, but stay safe)
if base_js_name == simd_js_name:
    base_js_name = base_js_name.replace(".js", "-nosimd.js")
if base_wasm_name == simd_wasm_name:
    base_wasm_name = base_wasm_name.replace("_bg.wasm", "-nosimd_bg.wasm")

shutil.copy2(base_js[0], os.path.join(dist_final, base_js_name))
shutil.copy2(base_wasm[0], os.path.join(dist_final, base_wasm_name))

index_path = os.path.join(dist_final, "index.html")
with open(index_path, "r", encoding="utf-8") as f:
    html = f.read()

# Replace Trunk's static single-module loader with runtime WebAssembly SIMD128 feature detection
loader_re = re.compile(
    r'<script type="module">\s*import init, \* as bindings from [^\n]+.*?TrunkApplicationStarted.*?</script>',
    re.DOTALL,
)
dual_loader = f"""<script type="module">
const supportsSimd = (() => {{
  try {{
    return typeof WebAssembly === 'object' && WebAssembly.validate(new Uint8Array([
      0,97,115,109,1,0,0,0,1,5,1,96,0,1,123,3,2,1,0,10,10,1,8,0,65,0,253,15,253,98,11
    ]));
  }} catch (_) {{ return false; }}
}})();
window.__bohatSimd = supportsSimd;
const jsUrl = supportsSimd ? '/{simd_js_name}' : '/{base_js_name}';
const wasmUrl = supportsSimd ? '/{simd_wasm_name}' : '/{base_wasm_name}';
const bindings = await import(jsUrl);
const wasm = await bindings.default({{ module_or_path: wasmUrl }});
window.wasmBindings = bindings;
dispatchEvent(new CustomEvent("TrunkApplicationStarted", {{ detail: {{ wasm, simd: supportsSimd }} }}));
</script>"""

new_html, count = loader_re.subn(dual_loader, html, count=1)
if count != 1:
    raise SystemExit("Error: failed to patch Trunk module loader in dist/index.html")

# Remove static <link rel="preload" ..._bg.wasm> so non-SIMD browsers don't double-download the SIMD WASM
new_html = re.sub(r'<link rel="(?:module)?preload" href="/bohat-draw-[^"]+"[^>]*>', '', new_html)

with open(index_path, "w", encoding="utf-8") as f:
    f.write(new_html)

print(f"  Dual WASM wired: SIMD={simd_wasm_name} ({os.path.getsize(simd_wasm[0]):,} B) | Fallback={base_wasm_name} ({os.path.getsize(base_wasm[0]):,} B)")
PY

  rm -rf "${DIST_BASE}"
}

case "${TARGET}" in
  desktop) build_desktop ;;
  server)  build_server ;;
  web)     build_web ;;
  all)
    build_desktop
    build_server
    build_web
    ;;
  *)
    echo "Usage: $0 [all|desktop|server|web]"
    exit 1
    ;;
esac

echo "==> Airgap build (${TARGET}) completed successfully."
