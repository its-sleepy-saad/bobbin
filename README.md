# Bobbin

Bobbin keeps your day on plan. You pick today's tasks in the morning, and Bobbin watches what's on your screen. When you drift or start doomscrolling, it nudges you, and one tap on **Switch** takes you back to exactly where you left off.

This is the Windows app plus the Chrome/Edge extension. Everything stays on your PC.

## Install

1. Download `bobbin-windows` from the latest run on the [Actions tab](../../actions) (or from Releases). It holds the `.msi` and `bobbin-extension.zip`.
2. Run the `.msi`. Bobbin starts with Windows and lives in the tray.
3. Unzip `bobbin-extension.zip`. In Chrome or Edge, open `chrome://extensions`, turn on **Developer mode**, click **Load unpacked** and pick the unzipped folder.
4. Click the Bobbin extension icon and type the **browser code** shown at the top of the Bobbin window.

## What's in here

| Folder | What it is |
| --- | --- |
| `core/` | The engine: rules, drift, doomscroll score, attention span, nudge picking, claims. Pure Rust, no Windows code. |
| `host/` | The service: SQLite storage, the browser bridge (WebSocket on `127.0.0.1:47821`), Windows window and idle tracking, search. |
| `app/` | The desktop app: Tauri 2 shell (`src-tauri/`) and the screens (`ui/`). |
| `extension/` | The browser extension: page activity, video position, quiet mode for feeds, in-page nudges. |

## Develop

```sh
cargo test -p bobbin-core -p bobbin-host   # engine and service tests
cd app && npm ci && npm run dev            # screens in a browser, with a stand-in backend
cd app && npx tauri dev                    # the real app
```

In debug builds, `BOBBIN_TICK_MS=1500` makes each minute tick every 1.5 s, so drift and nudges can be tested quickly.

Pushing to `main` builds the MSI on GitHub Actions. Tagging `v*` also makes a release.

## Not in this build yet

The embedding model and the local LLM (downloaded after install) come in the next pass. Until then Bobbin judges relatedness by word overlap with your task and its materials.
