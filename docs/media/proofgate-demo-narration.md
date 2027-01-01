# Proofgate — narrated demo (optional E8)

**Deliverable:** `docs/media/proofgate-demo-narrated.mp4`

| | |
| --- | --- |
| Duration | **92.10 s** (video stream 92.100 s, audio stream 92.087 s) |
| Picture | H.264 (High, `yuv420p`), 1280×720, 30 fps, 2,763 frames, ~485 kb/s |
| Sound | AAC LC, 44.1 kHz, stereo, ~130 kb/s; `volumedetect` mean −23.5 dB, max −5.9 dB |
| File | 7,178,624 bytes, MP4 with `faststart` |
| SHA-256 | `9AB28D0DC003499375753EE49188C8648D5F7D6CB09D3056DA0BEC4C5320394D` |
| Recorded / built | 2026-12-22, from repo state on disk (`target\debug\guard.exe`, version `guard 0.1.0`) |

Every slide has a visible top label banner and the same small footer:
`TTS narration · real recorded outputs · no mainnet`.

This is a **new, separate file**. The existing silent clip
`docs/media/proofgate-demo.mp4` (SHA-256 `632AAA3C21C8281693FB6CE72ED65B43BAF091055C29389CB4050DFFB1F4C49C`)
and all existing frames, GIF and dashboard screenshots were left unchanged.

---

## How this was made (honest notes)

- **Narration is synthetic, not a human voice.** It was generated with Windows SAPI
  (`System.Speech.Synthesis.SpeechSynthesizer`), voice **Microsoft Zira Desktop** (en-US),
  speech rate **+1** (about 150–160 words per minute), volume 100, one WAV per slide.
  Windows SAPI pads each file with about 0.67 s of trailing silence; the synthesis step
  is unchanged in the script below, and a separate trim step keeps 60 ms before the first
  speech sample and 100 ms after the last one before timing the slides.
- **All CLI text shown is real recorded output.** `target\debug\guard.exe` was run in
  the repo root on 2026-12-22 and stdout was captured to files. Slides display that
  captured text verbatim; long lines are soft-wrapped for the 1280 px slide, and a final
  `exit code N` line is added from the observed PowerShell `$LASTEXITCODE` (the tool
  itself prints only its normal stdout, not that line). Colours are presentation only.
- **Dashboard slides are crops of the real screenshots** already committed in
  `docs/media/`: `dashboard-home.png` (crop y=366–1008, scaled 0.98× to fit) and
  `dashboard-tampered.png` (two 1:1 crops, y=640–846 and y=1650–1985). Nothing inside
  the screenshots was edited or retyped.
- **No mainnet claim, no new on-chain transactions.** Demo production ran only the local
  CLI and local tools. The only testnet material that appears is what is already visible
  in the committed dashboard screenshot (network label `testnet`).
- **Spoken vs on-screen wording.** The TTS script spells out a few tokens for clean
  pronunciation: on-screen `report_digest` is spoken "report digest", and on-screen
  `0.1.0` is spoken "zero point one point zero". The slides keep the exact tool text.
- **Terminal slides are not a screen recording.** They are re-rendered from the captured
  stdout (dark terminal panel, Consolas) so the text stays readable at 720p. Slides are
  hard cuts at 30 fps; the MP4 container reports 92.10 s while the padded narration WAV is
  92.087 s because of frame quantisation (2,763 frames at 30 fps).

---

## Narration script (exact TTS text)

These are the exact strings passed to `SpeechSynthesizer.Speak()`.

**Slide 1 — Title (0.00–9.28 s)**
> Proofgate is an independent upgrade-safety gate for Soroban contracts. It scans upgrades, and verifies receipts by recomputing them from source and wasm.

**Slide 2 — `guard scan`, vulnerable fixture pair (9.28–20.20 s)**
> guard scan compares the vulnerable fixture pair and exits one with six findings: four high, two medium, including an unprotected upgrade, removed authorisation, and drifted storage keys.

**Slide 3 — `guard scan`, remediated fixture pair (20.20–28.36 s)**
> On the remediated fixture pair, the scan reports zero findings, verdict pass, exit zero, and prints the report digest.

**Slide 4 — `guard verify`, example receipt (28.36–37.26 s)**
> Next, guard verify recomputes the example receipt from source and wasm. All seven fields match, ending verified, exit zero.

**Slide 5 — `guard verify`, tampered receipt (37.26–46.37 s)**
> Now replace report digest with sixty-four zeros. guard verify flags mismatch on report digest and exits one: do not trust this attestation.

**Slide 6 — Dashboard home (46.37–57.54 s)**
> The read-only dashboard lists seven evidence bundles, from scans to wasm diffs. Build information shows tool zero point one point zero, the guard binary hash, and the source commit.

**Slide 7 — Dashboard, tampered receipt report (57.54–67.94 s)**
> The tampered receipt bundle shows rejected, exit one, and do not trust this attestation. Its verification log flags report digest mismatch: zeros in the receipt.

**Slide 8 — `guard wasm diff`, both directions (67.94–83.42 s)**
> guard wasm diff compares compiled public interfaces. Registry version one to two adds rotation entry points: seven low changes, pass, exit zero. The reverse removes them: seven high, breaking, fail, exit one.

**Slide 9 — Closing (83.42–92.09 s)**
> Proofgate is open source, with a read-only dashboard and a command-line tool. Everything shown is real local output, with no mainnet deployment.

---

## Slide / timestamp table

`duration = max(planned, trimmed narration + 0.6 s)` for every slide. Sum of trimmed
narration audio = 86.686 s. In the event, `trimmed narration + 0.6 s` exceeded the
planned floor on all nine slides, so every slide duration equals narration + 0.6 s
(rounded to the 22.05 kHz sample grid).

| # | Start–End (s) | Duration | Banner label | What is on screen (real source) | Narration + 0.6 s vs planned |
| --- | --- | --- | --- | --- | --- |
| 1 | 0.00–9.28 | 9.284 s | Proofgate — independent upgrade-safety gate for Soroban contracts | Title card: tagline, three tool cards (`guard scan`, `guard attest · verify`, `guard wasm diff`), repo and dashboard URLs | 9.284 s vs 9.0 s |
| 2 | 9.28–20.20 | 10.912 s | guard scan — vulnerable fixture pair | Captured stdout of `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate`: `verdict=fail`, 6 findings, digest, exit code 1 | 10.912 s vs 10.5 s |
| 3 | 20.20–28.36 | 8.166 s | guard scan — remediated fixture pair | Captured stdout of the remediated pair: `verdict=pass`, 0 findings, digest, exit code 0; summary cards `0 findings`, `verdict=pass`, `exit code 0` | 8.166 s vs 8.0 s |
| 4 | 28.36–37.26 | 8.900 s | guard verify — example receipt recomputed from source + wasm | Captured stdout of `guard verify --receipt docs/demo/receipt.json …`: 7 × `MATCH`, `VERIFIED`, exit code 0 | 8.900 s vs 8.5 s |
| 5 | 37.26–46.37 | 9.109 s | guard verify — tampered receipt must be rejected | Captured stdout of `guard verify` on a copy of that receipt with `report_digest` = 64 zeros: `MISMATCH report_digest`, final `MISMATCH… do not trust this attestation`, exit code 1 | 9.109 s vs 9.0 s |
| 6 | 46.37–57.54 | 11.166 s | Read-only dashboard — 7 evidence bundles and build information | Real crop of `docs/media/dashboard-home.png` (y=366–1008, 0.98×): build info (tool 0.1.0, guard binary SHA-256 prefix, source commit prefix) and cards for all 7 evidence bundles (second row cropped below the titles) | 11.166 s vs 10.5 s |
| 7 | 57.54–67.94 | 10.397 s | Dashboard — tampered receipt report is rejected | Two 1:1 crops of `docs/media/dashboard-tampered.png`: `Verification mismatch` / `REJECTED` / `exit 1` / “Do not trust this attestation.” and the `Verification log` with `MISMATCH report_digest` | 10.397 s vs 10.0 s |
| 8 | 67.94–83.42 | 15.481 s | guard wasm diff — compatible v1 → v2 passes, breaking v2 → v1 fails | Captured stdout of both `guard wasm diff` runs: registry v1 → timelock v2 = 7 low changes, pass, exit 0; timelock v2 → registry v1 = 7 high changes, fail, exit 1 | 15.481 s vs 14.5 s |
| 9 | 83.42–92.09 | 8.671 s | Proofgate — links and honest scope | Closing card: repository and dashboard URLs, CLI commands, composite GitHub Action + demo workflow, scope notes (no mainnet, testnet evidence in docs/verification, TTS + real outputs, existing silent clip unchanged) | 8.671 s vs 8.5 s |

Total: **92.087 s** of padded audio (video stream 92.100 s).

### Per-slide narration audio measurements

| # | Trimmed narration (s) | +0.6 s | Planned (s) | Slide duration (s) |
| --- | --- | --- | --- | --- |
| 1 | 8.684 | 9.284 | 9.0 | 9.284 |
| 2 | 10.312 | 10.912 | 10.5 | 10.912 |
| 3 | 7.566 | 8.166 | 8.0 | 8.166 |
| 4 | 8.300 | 8.900 | 8.5 | 8.900 |
| 5 | 8.509 | 9.109 | 9.0 | 9.109 |
| 6 | 10.566 | 11.166 | 10.5 | 11.166 |
| 7 | 9.797 | 10.397 | 10.0 | 10.397 |
| 8 | 14.881 | 15.481 | 14.5 | 15.481 |
| 9 | 8.071 | 8.671 | 8.5 | 8.671 |

---

## Real outputs and observed exit codes

Run from the repo root with PowerShell; exit codes are the observed `$LASTEXITCODE`.
All six commands completed with the expected statuses.

| # | Command (exact, as run) | Exit | Key real output shown on screen |
| --- | --- | --- | --- |
| 0 | `target\debug\guard.exe --version` | 0 | `guard 0.1.0` |
| 1 | `target\debug\guard.exe scan --baseline fixtures\vulnerable\baseline --candidate fixtures\vulnerable\candidate` | **1** | `guard 0.1.0 \| 1 file(s) \| high=4 medium=2 low=0 \| verdict=fail`; 6 named findings; `report_digest: 05b442f7afef9b6f8aa70885a7beff28d5c4a83dbef3fdab4dff9f8303a39add` |
| 2 | `target\debug\guard.exe scan --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate` | **0** | `guard 0.1.0 \| 1 file(s) \| high=0 medium=0 low=0 \| verdict=pass`; `report_digest: 1ae0057681788c2d2183ccd655b981802b9d05e146c50c69f204250a7457bf41` |
| 3 | `target\debug\guard.exe verify --receipt docs\demo\receipt.json --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate --wasm contracts\prebuilt\candidate.wasm` | **0** | 7 lines `MATCH` (`wasm_hash`, `report_digest`, `verdict`, `severity.high`, `severity.medium`, `severity.low`, `tool_version`); `VERIFIED: every field in the receipt recomputes from the current source and wasm` |
| 4 | `target\debug\guard.exe verify --receipt C:\Users\Devine\AppData\Local\Temp\opencode\e8-video\tampered-receipt.json --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate --wasm contracts\prebuilt\candidate.wasm` | **1** | `MATCH wasm_hash`; `MISMATCH report_digest: receipt=000…000 recomputed=1ae00576…7bf41`; `MATCH` for verdict/severity/tool_version; `MISMATCH: at least one receipt field does not recompute - do not trust this attestation` |
| 5 | `target\debug\guard.exe wasm diff contracts\prebuilt\registry.wasm contracts\prebuilt\registry-timelock.wasm` | **0** | `guard 0.1.0 \| wasm diff \| verdict=pass \| changes=7`; 7 `[low]` additions (6 entry points + `RotationRequest`) |
| 6 | `target\debug\guard.exe wasm diff contracts\prebuilt\registry-timelock.wasm contracts\prebuilt\registry.wasm` | **1** | `guard 0.1.0 \| wasm diff \| verdict=fail \| changes=7`; 7 `[high]` removals (6 entry points + `RotationRequest`) |

The tampered receipt was made only in the scratch directory, from the committed
`docs\demo\receipt.json`, changing a single field:

```powershell
python -c "import json; r=json.load(open('docs/demo/receipt.json',encoding='utf-8')); r['report_digest']='0'*64; json.dump(r, open(r'C:\Users\Devine\AppData\Local\Temp\opencode\e8-video\tampered-receipt.json','w',encoding='utf-8'), indent=2)"
```

Scratch files capturing the raw stdout are in
`C:\Users\Devine\AppData\Local\Temp\opencode\e8-video\` (`scan-vulnerable.txt`,
`scan-remediated.txt`, `verify-docs-demo.txt`, `verify-tampered-tmp.txt`,
`wasm-pass.txt`, `wasm-fail.txt`, `version.txt`; PowerShell wrote them as UTF-16LE and
they were decoded to UTF-8 for rendering).

---

## Exact commands used to produce the deliverables

Scratch directory: `C:\Users\Devine\AppData\Local\Temp\opencode\e8-video\` (`$tmp`).
Tools: Python 3.11.9 + Pillow 13.0.0; FFmpeg/FFprobe 9.1-full_build (Gyan);
Windows PowerShell 5.1 `System.Speech`; fonts `segoeui.ttf`/`segoeuib.ttf` and
`consola.ttf`/`consolab.ttf` from `C:\Windows\Fonts`.

### 1. Capture real CLI output

```powershell
cd "C:\Users\Devine\Desktop\help oc\proofgate"
$tmp = "C:\Users\Devine\AppData\Local\Temp\opencode\e8-video"
$g = "target\debug\guard.exe"
& $g --version > "$tmp\version.txt" 2>&1; "version exit=$LASTEXITCODE"
& $g scan --baseline fixtures\vulnerable\baseline --candidate fixtures\vulnerable\candidate > "$tmp\scan-vulnerable.txt" 2>&1; "scanV exit=$LASTEXITCODE"
& $g scan --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate > "$tmp\scan-remediated.txt" 2>&1; "scanR exit=$LASTEXITCODE"
& $g wasm diff contracts\prebuilt\registry.wasm contracts\prebuilt\registry-timelock.wasm > "$tmp\wasm-pass.txt" 2>&1; "wasmPass exit=$LASTEXITCODE"
& $g wasm diff contracts\prebuilt\registry-timelock.wasm contracts\prebuilt\registry.wasm > "$tmp\wasm-fail.txt" 2>&1; "wasmFail exit=$LASTEXITCODE"
& $g verify --receipt docs\demo\receipt.json --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate --wasm contracts\prebuilt\candidate.wasm > "$tmp\verify-docs-demo.txt" 2>&1; "verify docs/demo exit=$LASTEXITCODE"
# tampered copy created as shown above, then:
& $g verify --receipt "$tmp\tampered-receipt.json" --baseline fixtures\remediated\baseline --candidate fixtures\remediated\candidate --wasm contracts\prebuilt\candidate.wasm > "$tmp\verify-tampered-tmp.txt" 2>&1; "verify tampered tmp exit=$LASTEXITCODE"
```

Observed: `version exit=0`, `scanV exit=1`, `scanR exit=0`, `wasmPass exit=0`,
`wasmFail exit=1`, `verify docs/demo exit=0`, `verify tampered tmp exit=1`.

### 2. Render the nine 1280×720 slides

`render_slides.py` (in `$tmp`, Pillow) reads the captured stdout files and the two
committed screenshots and writes `$tmp\slides\slide-01.png` … `slide-09.png`. Terminal
slides wrap the real captured lines to the panel width and pick the largest Consolas
size that fits; dashboard crops are pasted directly from `docs\media\*.png`.

```powershell
python "$tmp\render_slides.py"
```

### 3. Synthesize narration with Windows SAPI

`narration.json` holds the nine slide texts exactly as listed above. `tts.ps1` loops
over them; the core calls are:

```powershell
Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$s.SelectVoice('Microsoft Zira Desktop')
$s.Rate = 1
$s.Volume = 100
$s.SetOutputToWaveFile("$tmp\wav\slide-01.wav")   # ... NN = 01..09
$s.Speak($text)
$s.Dispose()
```

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "$tmp\tts.ps1"
```

Raw WAVs are 16-bit mono 22,050 Hz. `trim_wavs.py` keeps 60 ms before the first and
100 ms after the last sample above amplitude 300 (≈ −40 dBFS) and writes
`$tmp\wav_trim\slide-NN.wav`; speech itself is not altered. Trimmed durations were
measured with `ffprobe -show_entries format=duration`:
8.684, 10.312, 7.566, 8.300, 8.509, 10.566, 9.797, 14.881, 8.071 s.

### 4. Pad narration and assemble

`build_audio.py` computes `duration = max(planned, narration + 0.6)`, pads each trimmed
WAV with silence to that duration, concatenates them into `narration_full.wav`, and
writes `concat.txt` (image files + durations) and `timeline.json`. It printed
`total duration: 92.087s, samples: 2030519 @ 22050 Hz`.

```powershell
python "$tmp\build_audio.py"
Set-Location $tmp
& $ffmpeg -y -hide_banner -loglevel warning -f concat -safe 0 -i concat.txt -i narration_full.wav `
  -map 0:v:0 -map 1:a:0 -vf "fps=30,format=yuv420p" `
  -c:v libx264 -preset medium -crf 18 -profile:v high -level 3.1 -r 30 -g 60 `
  -c:a aac -b:a 160k -ar 44100 -ac 2 -movflags +faststart -t 92.087 `
  "C:\Users\Devine\Desktop\help oc\proofgate\docs\media\proofgate-demo-narrated.mp4"
```

FFmpeg exit code: `0`.

### 5. Verification of the final file

```powershell
& $ffprobe -v error -show_entries "format=format_name,duration,size,bit_rate:stream=index,codec_name,codec_type,profile,width,height,pix_fmt,r_frame_rate,avg_frame_rate,nb_frames,sample_rate,channels,channel_layout,bit_rate,duration" -of json docs\media\proofgate-demo-narrated.mp4
& $ffmpeg -hide_banner -nostats -i docs\media\proofgate-demo-narrated.mp4 -map 0:a:0 -af volumedetect -f null -
```

Observed ffprobe: format `mov,mp4,m4a,3gp,3g2,mj2`, duration `92.100000`, size
`7178624`, bit_rate `623550`; video `h264` High, `1280x720`, `yuv420p`, `30/1`,
`2763` frames, duration `92.100000`; audio `aac` LC, `44100` Hz, 2 channels (stereo),
duration `92.087007`. Observed volumedetect: `mean_volume: -23.5 dB`,
`max_volume: -5.9 dB`.

Frames extracted at timestamps 0.05, 4.5, 14.7, 24.2, 32.7, 41.7, 51.9, 62.7, 75.6,
88.0 and 92.0 s were compared against the nine slide PNGs: each matched its expected
slide (mean absolute pixel difference 1.0–1.2 on a 0–255 scale; the next-closest slide
was ≥ 7.2). The first and last frames were also inspected visually. The timeline is
hard-cut, so a frame sampled right at a boundary simply belongs to the next slide.

---

## Production readiness

- Narration is a Windows SAPI synthetic voice (Zira), not a human recording; pacing and
  emphasis are those of the TTS engine. It is clear and calm but recognisably robotic.
- Terminal slides are re-rendered from captured stdout with soft wrapping, not a video
  capture of a live console window; colour is applied per line for readability.
- Dashboard slides show selected crops of the existing full-page screenshots (the home
  screenshot is 1280×2400; the tampered report is 1280×2200), scaled at most 0.98×.
- Slides change on hard cuts; there are no transitions, music, or animated cursor.
- The video container is 92.10 s (MP4) vs 92.087 s of padded narration because 30 fps
  frame quantisation adds one partial frame at the end.
