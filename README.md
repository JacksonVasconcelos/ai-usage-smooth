# ai-usage-smooth

<img width="775" height="1079" alt="image" src="https://github.com/user-attachments/assets/352921b9-2a89-47e1-aa67-3d0bc25d1cb5" />


The limits of your AI subscriptions on the bar of [Smooth](https://github.com/fursonek/smooth), the shell for Windows 11: a ring for each account, and on a
click every limit with its reset and its pace. Claude, Codex, Copilot, SuperGrok, Antigravity, Cursor, OpenRouter and everything else
[ai-usagebar](https://github.com/akitaonrails/ai-usagebar) can read.

[Português](README.pt-BR.md)

Smooth has an *AI limits* island of its own, which reads a few services and any file in its format. This program asks ai-usagebar for all of yours and keeps such a file
up to date. Smooth itself is not modified, so its updates keep working.

## Install

Needs Windows 11 and Smooth 0.7 or newer, started once.

1. Download the zip from the [latest release](https://github.com/JacksonVasconcelos/ai-usage-smooth/releases/latest) and unpack it. The programs are not signed, so
   Windows may warn; compare the checksum with `SHA256SUMS.txt`.
2. In that folder:

   ```powershell
   .\ai-usage-smooth.exe install --replace-native
   ```

3. If the island is not on your bar, switch it on in Smooth under *Settings → Islands*. Which account is on the bar and which only in the panel is chosen under
   *Settings → AI limits*.

`--replace-native` turns off Smooth's own reading of T3 Code, Claude and Codex. Without it, those accounts show twice.

Which services are read, and API keys, are set in ai-usagebar's
[`config.toml`](https://github.com/akitaonrails/ai-usagebar/blob/main/docs/configuration.md). ai-usagebar itself does not have to be installed. If it is, both share the settings and
the cache and do not ask the services twice.

### From an ai-usage-web server

If [ai-usage-web](https://github.com/JacksonVasconcelos/ai-usage-web) already collects your limits, take them from there:

```powershell
.\ai-usage-smooth.exe install --replace-native --url http://server:8790 --token-file C:\path\to\token.txt
```

The file has the token alone, or is a `.env` with `AIUW_TOKEN=…`. It is read each time and never copied. Over plain `http://` the token can be read by others in
the same network.

## What it changes

| | |
|---|---|
| `%LOCALAPPDATA%\Programs\ai-usage-smooth` | the two programs |
| `%LOCALAPPDATA%\ai-usage-smooth` | settings, `limits.json`, log |
| `HKCU\…\CurrentVersion\Run` | starts the agent with Windows (not with `--no-autostart`) |
| `%LOCALAPPDATA%\Smooth\config.toml` | one line in `[ai] sources`, and the three switches with `--replace-native`; a copy of the old file is put next to it |

`ai-usage-smooth uninstall` takes it all back. Only the copy of the old Smooth settings stays. The program is not on the `PATH`; call it with its folder:

```powershell
& "$env:LOCALAPPDATA\Programs\ai-usage-smooth\ai-usage-smooth.exe" status
```

`status` tells what is connected and how old the numbers are, `once` collects now, `run` keeps collecting in the window.

## Settings

`%LOCALAPPDATA%\ai-usage-smooth\config.toml`. All are optional, and a change counts from the next round.

```toml
source = "local"          # or "web"
interval_secs = 300       # 60 at least
exclude = ["copilot"]     # ids of ai-usagebar; "anthropic@work" for one account
breakdown = true          # parts of a limit, such as the products within SuperGrok's week

[web]
url = "http://127.0.0.1:8790"
token_file = 'C:\path\to\token.txt'
```

The variable `AI_USAGE_SMOOTH_TOKEN` takes the place of the file.

## What does not fit

The format of Smooth has no place for trend lines, error texts, reset credits or a refresh button. An account that fails keeps its last numbers for up to a week, and Smooth says how
old they are. Plugins with panels of their own are [proposed for Smooth](https://github.com/fursonek/smooth/pull/341); if they come, this can show more.

## Building

```powershell
cargo test
cargo build --release
```

`src/convert.rs` has the rules from one format to the other.

## Licence

[MIT](LICENSE). ai-usagebar is MIT, © AkitaOnRails. This project contains no code of Smooth and is independent of Smooth, ai-usagebar and the AI services it names.
