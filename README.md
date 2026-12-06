# Glide

A fast terminal for macOS that splits your shell into **command blocks**: each command and its output is its own block, typed in a real editor. It also shows how much context an AI coding agent has used while one runs in a tab.

Built with a Rust core, [Tauri 2](https://tauri.app) and React.

## Features

- **Command blocks.** Each command and its output form one block. The header shows the command, the directory, how long it took and the exit status, and failed commands are marked in red.
- **Editor-style input.** The command line is a CodeMirror editor with shell highlighting. Enter runs the command, Shift+Enter adds a new line, and Up/Down step through your history.
- **Context bar.** It shows the current directory and git branch.
- **Interactive programs.** Prompts such as `sudo` and `read` work inside their block, and full-screen programs (vim, htop, less) take over the whole pane.
- **Tabs.** `+` or ⌘T opens a new shell in the current directory, and ⌘1–⌘9 switch between tabs.
- **Agent usage ring.** While a tab runs `claude`, `codex` or `gemini`, a ring in the title bar shows how much of the context window is in use. It turns amber at 80% and red at 95%. Click it for tokens, model and session totals, and for Codex the 5-hour and weekly plan limits.
- **Raw fallback.** A shell without Glide's integration gets a classic full-pane terminal.

## Requirements

- macOS
- zsh. Blocks need zsh; other shells use the raw terminal.
- [Rust](https://rustup.rs) (stable)
- [Node.js](https://nodejs.org) 20.19 or later and [pnpm](https://pnpm.io)
- Xcode Command Line Tools: `xcode-select --install`

## Getting started

```bash
git clone https://github.com/Gokulakrishnxn/glide.git
```

```bash
cd glide
```

```bash
pnpm install
```

```bash
pnpm tauri dev
```

To build a standalone app (it ends up in `target/release/bundle/macos/Glide.app`):

```bash
pnpm tauri build --bundles app
```

## Tests

```bash
cargo test --workspace
```

```bash
pnpm test
```

```bash
pnpm typecheck
```

The Rust tests include an end-to-end run against a real `/bin/zsh`.

## How it works

```
React UI (src/)  ──invoke / Channel──▶  Tauri app (src-tauri/)  ──▶  glide-core (crates/glide-core/)
blocks, editor, tabs                    IPC commands                 PTY, shell integration, blocks,
                                                                     agent usage readers
```

- **Shell integration.** Glide starts zsh with a temporary `ZDOTDIR`. It loads your own `.zshenv`, `.zprofile` and `.zshrc` first, then adds hooks that mark prompts and commands with OSC 133 escape codes, the directory with OSC 7, and the git branch. Your rc files are not changed.
- **Blocks.** `glide-core` parses those marks out of the PTY byte stream and turns them into events: prompt ready, block started, output, block finished. Each block's output is drawn by its own xterm.js instance.
- **Agent usage.** Nothing is sent anywhere. Glide reads the session logs the agents already keep on your machine:

  | Agent | Log it reads |
  | --- | --- |
  | Claude Code | `~/.claude/projects/<folder>/<session>.jsonl` |
  | Codex | `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl` |
  | Gemini CLI | `~/.gemini/tmp/<project>/chats/session-*.json` |

  A tab only follows a log created after its agent started, so other sessions in the same folder aren't mixed in. Claude Code and Gemini CLI don't record plan limits, so only Codex shows them.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full design.

## Project layout

```
crates/glide-core/   Rust core, no Tauri dependency
  src/pty.rs           PTY sessions
  src/osc.rs           streaming OSC 133 / OSC 7 parser
  src/blocks.rs        turns shell marks into block events
  src/shell.rs         zsh integration install
  src/agent_usage/     Claude, Codex and Gemini usage readers
  shell/zsh/           the zsh hook scripts
src-tauri/           Tauri app: IPC commands and window setup
src/                 React UI
  app/                 window, tab bar
  blocks/              block list, per-block terminal, raw terminal
  editor/              command input and context bar
  agents/              usage ring and its popover
  state/               zustand stores for sessions, tabs and history
  ipc/                 typed wrappers around the Tauri commands
docs/                architecture notes
```

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Enter | Run the command |
| Shift+Enter | New line in the command |
| Up / Down | Previous / next command from history |
| Ctrl+C | Clear the input, or interrupt the running command |
| Ctrl+L | Clear finished blocks |
| ⌘T | New tab |
| ⌘1–⌘9 | Switch to a tab (⌘9 is the last one) |

## Status

Early and macOS-only. Planned but not built yet: AI command help, a command palette, searchable history and themes. Folders for them exist in `src/`, but they're empty.

## License

MIT. See [LICENSE](LICENSE).
