# Connecting Claude Code to Uplink

This lets Claude Code drive your open Uplink page: add and cable devices, type into consoles, read state. The pieces:

```
Claude Code --MCP (stdio)--> netsim-mcp --HTTP 127.0.0.1:4380--> relay.mjs --encrypted GitHub issue comments--> Uplink in your browser
```

Everything runs on your own machine and your own private GitHub repo.

## Prerequisites

- [Claude Code](https://docs.claude.com/en/docs/claude-code) installed and logged in.
- Node.js 18 or newer (the relay has no npm dependencies).
- A Rust toolchain (`rustup`) to build the MCP server.
- A GitHub account. The GitHub CLI (`gh`) is optional but makes setup easier.

## 1. Build and register the MCP server

```sh
cd core
cargo build --release --bin netsim-mcp
claude mcp add uplink -- "$(pwd)/target/release/netsim-mcp"
```

The `live` and `live_status` tools talk to the relay on `127.0.0.1:4380`. That port is fixed in the MCP server, so leave `RELAY_PORT` at its default unless you also change the code.

## 2. Create a private repo and issue

Either let the helper do it (needs `gh auth login` first):

```sh
node tools/relay/setup.mjs --create YOURNAME/uplink-relay
```

or by hand: create a **private** repository on GitHub, open one issue in it (any title), and note the issue number. Then run:

```sh
node tools/relay/setup.mjs --repo YOURNAME/uplink-relay --issue 1
```

`setup.mjs` creates a random 256-bit key at `~/.config/uplink-relay/key` (mode 600) if it does not exist, and prints your **setup link**. Add `--site <url>` if you host Uplink yourself; the default is `https://dchebab.github.io/uplink/`.

## 3. Make a fine-grained token

1. Go to <https://github.com/settings/personal-access-tokens/new>.
2. Give it a name and a short expiry (30 to 90 days is plenty).
3. Under **Repository access**, choose **Only select repositories** and pick the relay repo.
4. Under **Repository permissions**, set **Issues** to **Read and write**. Leave everything else at No access.
5. Click **Generate token** and copy it once.

The same token is used in two places: the browser (step 5) and the relay (step 4). You can also use two separate tokens.

## 4. Run the relay

```sh
RELAY_REPO=YOURNAME/uplink-relay RELAY_ISSUE=1 RELAY_TOKEN=github_pat_... node tools/relay/relay.mjs
```

If `RELAY_TOKEN` is not set, the relay uses `gh auth token`. Other settings: `RELAY_KEY_FILE` (default `~/.config/uplink-relay/key`), `RELAY_PORT` (default 4380), or put `repo`, `issue`, `keyFile`, `port` in a JSON file and set `RELAY_CONFIG=/path/to/config.json`. Check it with `curl http://127.0.0.1:4380/status`; `lastError` should be `null`.

To keep it running, a systemd user unit at `~/.config/systemd/user/uplink-relay.service`:

```ini
[Unit]
Description=Uplink relay

[Service]
Environment=RELAY_REPO=YOURNAME/uplink-relay
Environment=RELAY_ISSUE=1
EnvironmentFile=%h/.config/uplink-relay/env
ExecStart=/usr/bin/node /path/to/uplink/tools/relay/relay.mjs
Restart=always
RestartSec=5

[Install]
WantedBy=default.target
```

Put `RELAY_TOKEN=github_pat_...` in `~/.config/uplink-relay/env` (`chmod 600`), then `systemctl --user daemon-reload && systemctl --user enable --now uplink-relay`.

## 5. Connect the browser

1. Open the setup link from step 2 once. It stores the key and repo in that browser's local storage (the key is in the part after `#`, which is never sent to a server).
2. In Uplink choose **File > Connect assistant** and paste the token from step 3.

Use the same browser profile each time; the link only has to be opened once per device.

## 6. Use it

Start Claude Code and ask it to use the `live` tool, for example: "Using the live tool, add two PCs and a switch, cable them, and check they can reach each other." Keep the Uplink tab open. `live_status` shows whether the browser has been seen recently.

## Security notes

- The key never leaves your devices. GitHub stores only AES-256-GCM ciphertext in issue comments, and the relay deletes comments older than 3 minutes.
- The relay only forwards `netsim` operations to the page. It never runs commands on your computer, and it listens on 127.0.0.1 only.
- Anyone with the key and a token for the repo could read or send messages, so keep the repo private and the token scoped to that one repo.
- Never paste the setup link, key or token into a chat, issue or screenshot.
- If any of them is exposed: revoke the token at <https://github.com/settings/personal-access-tokens>, delete `~/.config/uplink-relay/key`, and run `setup.mjs` again to get a new key and link.

## Troubleshooting

- `relay not running`: start step 4.
- `lastError` mentions 401/403/404 in `/status`: wrong token, wrong repo name, or Issues permission missing.
- `timeout: the browser did not answer`: Uplink is not open, or File > Connect assistant has not been done in that tab.
