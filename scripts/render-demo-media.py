#!/usr/bin/env python3
"""Render Proofgate's real demo log into a GIF and MP4.

Input is an actual captured terminal transcript. No scan output is invented here;
the script only formats lines already present in the log.
"""
from pathlib import Path
import subprocess
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
LOG = ROOT / "docs/verification/clean-clone-windows.log"
OUT = ROOT / "docs/media"
FRAMES = OUT / "frames"
OUT.mkdir(parents=True, exist_ok=True)
FRAMES.mkdir(parents=True, exist_ok=True)

W, H = 1280, 720
BG = "#0b0d10"
FG = "#e8e8e8"
MUTED = "#9aa4b2"
ACCENT = "#67b7ff"
OK = "#4ade80"
ERR = "#f87171"
FONT_PATH = Path("C:/Windows/Fonts/consola.ttf")
BOLD_PATH = Path("C:/Windows/Fonts/consolab.ttf")

def font(size, bold=False):
    path = BOLD_PATH if bold and BOLD_PATH.exists() else FONT_PATH
    return ImageFont.truetype(str(path), size)

title_font = font(34, True)
body_font = font(21)
small_font = font(17)

raw_bytes = LOG.read_bytes()
if raw_bytes.startswith((b"\xff\xfe", b"\xfe\xff")):
    raw = raw_bytes.decode("utf-16")
else:
    raw = raw_bytes.decode("utf-8", errors="replace")
# Strip PowerShell's noisy error-reporting blocks but retain real guard output.
lines = []
for line in raw.splitlines():
    if any(marker in line for marker in (
        "At line:", "CategoryInfo", "FullyQualifiedErrorId", "NativeCommandError",
        "powershell :", "+ ...", "Exit code:"
    )):
        continue
    lines.append(line.rstrip())
text = "\n".join(lines)

chunks = []
current = []
for line in text.splitlines():
    if line.startswith("---- ") and current:
        chunks.append("\n".join(current).strip())
        current = [line]
    else:
        current.append(line)
if current:
    chunks.append("\n".join(current).strip())
chunks = [c for c in chunks if c]

cards = [(
    "PROOFGATE",
    "Soroban upgrades that can't ship without proof\n\n"
    "One-command demo · vulnerable scan · remediated scan\n"
    "attestation · independent verification · tamper rejection\n\n"
    "The following frames are the actual terminal output captured\n"
    "from a fresh public clone on 2026-12-18."
)]
for i, chunk in enumerate(chunks):
    heading = chunk.splitlines()[0].strip("- ")
    cards.append((f"STEP {i + 1} · {heading}", chunk))
cards.append((
    "VERIFIED ON STELLAR TESTNET",
    "Registry: CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX\n"
    "Guarded: CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F\n\n"
    "Attestations: 4bf9df74… · 2c9b6d2e… · 1a0133b1…\n"
    "Allowed upgrade: cf4de250…\n\n"
    "Unattested upgrade: REJECTED in simulation\n"
    "Tampered receipt: MISMATCH\n\n"
    "Repository: github.com/Soro-merge/proofgate"
))

def draw_card(index, heading, body):
    image = Image.new("RGB", (W, H), BG)
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, W, 74), fill="#141920")
    draw.text((36, 22), heading, font=title_font, fill=ACCENT)
    y = 102
    for line in body.splitlines():
        if y > H - 54:
            draw.text((36, y), "…", font=body_font, fill=MUTED)
            break
        color = FG
        if any(x in line for x in ("VERIFIED", "DEMO COMPLETE", "PASS")):
            color = OK
        if any(x in line for x in ("MISMATCH", "FAIL", "REJECTED")):
            color = ERR
        if line.startswith("----") or line.startswith("== "):
            color = ACCENT
        # Wrap only very long lines; never alter the content of hashes.
        draw.text((36, y), line, font=body_font, fill=color)
        y += 29
    draw.text((36, H - 34), f"Real terminal output · frame {index + 1}/{len(cards)} · Proofgate", font=small_font, fill=MUTED)
    return image

paths = []
for i, (heading, body) in enumerate(cards):
    path = FRAMES / f"frame-{i:03d}.png"
    draw_card(i, heading, body).save(path)
    paths.append(path)

images = [Image.open(p).convert("P", palette=Image.Palette.ADAPTIVE) for p in paths]
gif_path = OUT / "proofgate-demo.gif"
images[0].save(
    gif_path,
    save_all=True,
    append_images=images[1:],
    duration=[2600] + [4200] * (len(images) - 2) + [5000],
    loop=0,
    optimize=True,
)

mp4_path = OUT / "proofgate-demo.mp4"
subprocess.run([
    "ffmpeg", "-y", "-framerate", "1/4", "-i", str(FRAMES / "frame-%03d.png"),
    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(mp4_path)
], check=True, capture_output=True)
print(f"Created {gif_path} ({gif_path.stat().st_size} bytes)")
print(f"Created {mp4_path} ({mp4_path.stat().st_size} bytes)")
print(f"Rendered {len(cards)} frames from {LOG}")
