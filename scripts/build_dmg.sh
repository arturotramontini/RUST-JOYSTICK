#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

APP_NAME="RustJoystick"
BIN_NAME="rust-joystick"
BUNDLE_ID="com.arturotramontini.rust-joystick"
VERSION="$(awk -F '"' '/^version = / { print $2; exit }' Cargo.toml)"
ARCH="$(uname -m)"

DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/${APP_NAME}.app"
STAGING_DIR="$DIST_DIR/dmg-staging"
ICONSET_DIR="$DIST_DIR/AppIcon.iconset"
DMG_PATH="$DIST_DIR/${APP_NAME}-v${VERSION}-${ARCH}.dmg"

echo "==> 1/5 Compilazione release ($BIN_NAME v$VERSION, $ARCH)..."
cargo build --release

echo "==> 2/5 Creazione icona macOS (AppIcon.icns)..."
rm -rf "$ICONSET_DIR"
mkdir -p "$DIST_DIR" "$ICONSET_DIR"

python3 - "$ICONSET_DIR/base_1024.png" <<'PYEOF'
import math, struct, sys, zlib

W = H = 1024
buf = bytearray(W * H * 4)

def clamp(x, lo=0.0, hi=1.0):
    return lo if x < lo else (hi if x > hi else x)

def blend(idx, r, g, b, a):
    if a <= 0.0:
        return
    a = clamp(a)
    ia = 1.0 - a
    buf[idx]     = int(clamp(buf[idx] * ia + r * 255.0 * a, 0, 255))
    buf[idx + 1] = int(clamp(buf[idx + 1] * ia + g * 255.0 * a, 0, 255))
    buf[idx + 2] = int(clamp(buf[idx + 2] * ia + b * 255.0 * a, 0, 255))
    buf[idx + 3] = int(clamp(buf[idx + 3] + (255.0 - buf[idx + 3]) * a, 0, 255))

def dist_seg(px, py, x1, y1, x2, y2):
    dx, dy = x2 - x1, y2 - y1
    l2 = dx * dx + dy * dy
    if l2 < 1e-6:
        return math.hypot(px - x1, py - y1)
    t = clamp(((px - x1) * dx + (py - y1) * dy) / l2)
    return math.hypot(px - (x1 + t * dx), py - (y1 + t * dy))

# Sfondo squircle macOS scuro con gradiente radiale
pad = 72.0
rad = 210.0
cx, cy = W * 0.5, H * 0.5

for y in range(H):
    for x in range(W):
        # Signed distance a rounded rect
        qx = abs(x - cx) - (W * 0.5 - pad - rad)
        qy = abs(y - cy) - (H * 0.5 - pad - rad)
        sd = math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - rad
        if sd > 1.5:
            continue
        aa = clamp(0.5 - sd)
        idx = (y * W + x) * 4

        # Gradiente profondo notte/spazio
        ny = (y - pad) / (H - 2 * pad)
        nx = (x - cx) / (W * 0.5)
        glow = math.exp(-(nx * nx + (ny - 0.58) ** 2) * 3.5)
        r = 0.04 + 0.04 * glow
        g = 0.06 + 0.14 * glow
        b = 0.11 + 0.19 * glow
        buf[idx]     = int(r * 255)
        buf[idx + 1] = int(g * 255)
        buf[idx + 2] = int(b * 255)
        buf[idx + 3] = int(aa * 255)

        # Mezza cupola turchese (arco ellittico)
        ex = (x - cx) / 360.0
        ey = (y - 680.0) / 310.0
        if y <= 685:
            ed = math.hypot(ex, ey)
            if ed <= 1.0:
                blend(idx, 0.04, 0.45, 0.48, 0.20 * aa)
            ring_d = abs(ed - 1.0) * 335.0
            if ring_d < 8.0:
                blend(idx, 0.18, 0.78, 0.80, clamp(1.0 - ring_d / 8.0) * 0.85 * aa)

        # Linea base del piano
        if abs(y - 680.0) < 4.5 and abs(x - cx) < 365.0:
            blend(idx, 0.25, 0.72, 0.78, clamp(1.0 - abs(y - 680.0) / 4.5) * 0.75 * aa)

        # Cupola di protezione interna (rosa chiaro)
        ix = (x - cx) / 145.0
        iy = (y - 680.0) / 145.0
        if y <= 682:
            idist = math.hypot(ix, iy)
            if idist <= 1.0:
                blend(idx, 1.0, 0.72, 0.86, 0.16 * aa)
            iring = abs(idist - 1.0) * 145.0
            if iring < 5.0:
                blend(idx, 1.0, 0.76, 0.88, clamp(1.0 - iring / 5.0) * 0.70 * aa)

        # Raggio laser rosso (G1) verso alto-destra
        d_red = dist_seg(x, y, 520, 610, 775, 455)
        if d_red < 24.0:
            blend(idx, 1.0, 0.12, 0.12, math.exp(-(d_red / 9.0) ** 2) * 0.95 * aa)

        # Raggio laser ciano (G2) verso alto-sinistra
        d_cyan = dist_seg(x, y, 504, 520, 260, 385)
        if d_cyan < 24.0:
            blend(idx, 0.10, 0.88, 1.0, math.exp(-(d_cyan / 9.0) ** 2) * 0.95 * aa)

        # Raggio mirino verde sottile
        d_grn = dist_seg(x, y, 520, 610, 675, 395)
        if d_grn < 8.0:
            blend(idx, 0.0, 0.95, 0.15, clamp(1.0 - d_grn / 8.0) * 0.80 * aa)

        # Nemico + cerchio verde di aggancio (LOCK)
        dx_e, dy_e = x - 675.0, y - 395.0
        de = math.hypot(dx_e, dy_e)
        if de < 24.0:
            blend(idx, 1.0, 0.72, 0.10, clamp((24.0 - de) / 3.0) * aa)
        if abs(de - 44.0) < 5.5:
            blend(idx, 0.0, 0.95, 0.15, clamp(1.0 - abs(de - 44.0) / 5.5) * 0.95 * aa)

        # Tubo verticale + base torretta + 2 cannoni
        if abs(x - cx) < 16.0 and 485.0 <= y <= 680.0:
            shade = 0.55 + 0.35 * (1.0 - abs(x - cx) / 16.0)
            blend(idx, 0.55 * shade, 0.62 * shade, 0.72 * shade, aa)
        if abs(x - cx) < 62.0 and 636.0 <= y <= 680.0:
            blend(idx, 0.16, 0.80, 0.92, aa)
        # Cannone 1 (arancione, sotto)
        if dist_seg(x, y, 488, 610, 565, 590) < 18.0:
            blend(idx, 1.0, 0.50, 0.14, aa)
        # Cannone 2 (ciano, sopra)
        if dist_seg(x, y, 536, 525, 455, 502) < 18.0:
            blend(idx, 0.18, 0.78, 0.96, aa)

        # Bordo sottile dello squircle
        if -6.0 < sd < 1.0:
            blend(idx, 0.45, 0.65, 0.82, clamp(1.0 - abs(sd + 2.5) / 3.5) * 0.45)

def write_png(path, width, height, rgba):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    raw = bytearray()
    stride = width * 4
    for row in range(height):
        raw.append(0)
        raw.extend(rgba[row * stride : (row + 1) * stride])
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)))
        f.write(chunk(b"IDAT", zlib.compress(bytes(raw), 6)))
        f.write(chunk(b"IEND", b""))

write_png(sys.argv[1], W, H, buf)
PYEOF

BASE_PNG="$ICONSET_DIR/base_1024.png"
for sz in 16 32 128 256 512; do
    sips -z "$sz" "$sz" "$BASE_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    sips -z "$sz2" "$sz2" "$BASE_PNG" --out "$ICONSET_DIR/icon_${sz}x${sz}@2x.png" >/dev/null
done
rm -f "$BASE_PNG"

echo "==> 3/5 Assemblaggio bundle ${APP_NAME}.app..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "target/release/$BIN_NAME" "$APP_DIR/Contents/MacOS/$BIN_NAME"
chmod +x "$APP_DIR/Contents/MacOS/$BIN_NAME"
if ! iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/AppIcon.icns"; then
    echo "iconutil non ha convertito l'iconset; uso il PNG 512x512 con sips."
    sips -s format icns "$ICONSET_DIR/icon_512x512.png" --out "$APP_DIR/Contents/Resources/AppIcon.icns" >/dev/null
fi
rm -rf "$ICONSET_DIR"

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>it</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST

echo "==> 4/5 Firma ad-hoc Apple Silicon..."
codesign --force --deep --sign - "$APP_DIR"

echo "==> 5/5 Generazione immagine disco ${DMG_PATH}..."
rm -rf "$STAGING_DIR" "$DMG_PATH"
mkdir -p "$STAGING_DIR"
cp -R "$APP_DIR" "$STAGING_DIR/"
ln -s /Applications "$STAGING_DIR/Applications"

hdiutil create \
    -volname "$APP_NAME" \
    -srcfolder "$STAGING_DIR" \
    -ov \
    -format UDZO \
    "$DMG_PATH"

rm -rf "$STAGING_DIR"
ls -lh "$DMG_PATH"
echo "FATTO: $DMG_PATH"
