# Glide — Architecture

Glide is an AI-native terminal: a native-speed PTY core written in Rust, a
Tauri shell, and a React/TypeScript UI that renders terminal output with
xterm.js. This document describes the modules, how data moves between the
Rust core and the UI, and the IPC contract.

## 1. Goals that shape the design

| Goal | Consequence |
| --- | --- |
| Feels like a native terminal | PTY I/O, OSC parsing and UTF-8 decoding run on dedicated Rust threads; the UI only paints. |
| Works like an editor | Input is a real editor (CodeMirror 6), not the shell's line editor. The PTY sees a finished command. |
| Blocks | The shell tells us where commands start and end (OSC 133). The core turns the byte stream into block events. |
| Power users first | Anything can fall back to "raw" mode: when a program takes over the screen (vim, htop) or the shell has no integration, keystrokes go straight to the PTY. |
| Privacy | AI is opt-in. Output is only sent when the user ticks a box for that request, and everything goes through secret redaction in Rust first. Keys live in the OS keychain. |

## 2. Modules

```
┌──────────────────────────── UI (WebView: React + TS) ──────────────────────────────┐
│  app/        layout shell, tabs, split panes, keyboard router                       │
│  blocks/     block list, per-block xterm view, block actions (copy/rerun/explain)   │
│  editor/     CodeMirror input, shell highlighting, autocomplete source              │
│  ai/         Cmd+K command bar, explain-and-fix dialog, consent UI                  │
│  palette/    command palette + fuzzy matcher, action registry                       │
│  history/    full-text history search panel                                        │
│  theme/      design tokens → CSS variables + xterm theme                            │
│  state/      Zustand stores (sessions, layout, settings, ui)                        │
│  ipc/        typed wrappers around invoke() and Channels — the only place that      │
│              knows command names                                                   │
└───────────────────────────────────────▲─────────────────────────────────────────────┘
                     invoke (request/response) │  Channel<SessionEvent> (stream)
┌───────────────────────────────────────┴───── src-tauri (glide app crate) ──────────┐
│  commands/   #[tauri::command] handlers: pty, history, complete, ai, themes, kv    │
│  ai/         provider-agnostic client (OpenAI-compatible; Ollama via /v1)           │
│  keychain    OS keychain via `keyring`                                              │
│  state       AppState { sessions, db, config }                                      │
└───────────────────────────────────────▲─────────────────────────────────────────────┘
                                        │ plain Rust calls
┌───────────────────────────────────────┴───── crates/glide-core (no Tauri) ─────────┐
│  pty         spawn shell in a PTY, reader thread, writer, resize, kill             │
│  osc         streaming OSC 133 / OSC 7 parser (split-chunk safe)                   │
│  blocks      BlockTracker: parser events → BlockStarted/Output/BlockFinished       │
│  shell       shell detection + integration scripts (zsh, bash, fish)                │
│  history     SQLite (FTS5) store for commands, output, settings, workflows         │
│  complete    completion engine: commands, flags, paths, git branches, history      │
│  redact      secret redaction before any AI call                                   │
│  risk        risky-command classifier (rm -rf, sudo, force push, …)                │
│  theme       TOML theme parsing + validation                                       │
│  ansi        ANSI stripping for indexing and AI context                            │
└─────────────────────────────────────────────────────────────────────────────────────┘
```

Why a separate core crate: everything that matters for correctness (parsing,
redaction, risk, history) is unit-testable with `cargo test -p glide-core`,
which builds in seconds and does not need a WebView. The Tauri crate is a thin
adapter.

## 3. Data flow

### 3.1 Running a command

```
 user types in editor ──Enter──▶ ipc.runCommand(sessionId, "git status")
                                     │
                          src-tauri::pty_run_command
                                     │  tracker.expect_command("git status")
                                     ▼
                       PTY writer: "\e[200~git status\e[201~\r"   (bracketed paste)
                                     │
                         shell runs; our hooks print OSC 133 marks
                                     ▼
 reader thread ─ bytes ─▶ OscParser ─ events ─▶ BlockTracker ─ SessionEvent ─▶ Channel
                                                                           │
   UI: sessions store ◀────────────────────────────────────────────────────┘
       BlockStarted  → new block (command, cwd, startedAt)
       Output        → write into that block's xterm
       BlockFinished → exitCode, durationMs; history row written by the core
       PromptReady   → editor re-enabled, cwd/git branch refreshed
```

### 3.2 Shell integration (OSC 133)

The shell is started with our integration script injected (ZDOTDIR for zsh,
`--rcfile` for bash, `--init-command` for fish). The script sources the user's
normal config and then adds hooks:

| Mark | Emitted by | Meaning |
| --- | --- | --- |
| `OSC 133;A` | precmd / before prompt | prompt starts |
| `OSC 133;B` | end of prompt | prompt ends, input begins |
| `OSC 133;C` | preexec | command output begins |
| `OSC 133;D;<exit>` | precmd (next) | command finished with exit code |
| `OSC 7;file://host/path` | precmd | current working directory |

Bytes between A and C (prompt and echoed command) are dropped: Glide draws its
own prompt header and already knows the command. Bytes after C go to the
current block. Without integration (no marks seen within the first prompt),
the session runs in raw mode — one full xterm, exactly like a classic terminal.

### 3.3 Full-screen and interactive programs

While a block is running its xterm forwards keystrokes to the PTY, so REPLs,
`ssh` and password prompts work. When the program switches to the alternate
screen (`CSI ?1049h`), that block's view grows to fill the pane until it
switches back.

### 3.4 AI request

```
 Cmd+K "find big files" ─▶ ipc.aiGenerate(prompt, ctx{cwd, shell, os})
                                │ src-tauri::ai: redact(prompt) → provider.chat()
                                ▼
                     { command, explanation } ─▶ core::risk::assess(command)
                                ▼
 UI shows command + explanation + risk warnings; nothing runs until Enter/“Run”.
```

"Explain and fix" sends the command and exit code. Output is only included
when the user ticks "include output" in that dialog, and it is redacted and
capped (last 200 lines) in Rust, never in the UI.

## 4. IPC design

* **Requests** use `invoke` with typed wrappers in `src/ipc/`. All payloads are
  camelCase JSON (`#[serde(rename_all = "camelCase")]`).
* **Streams** use one `tauri::ipc::Channel<SessionEvent>` per session, handed
  over in `pty_spawn`. Channels are ordered and cheaper than global events,
  and each session's events can only go to the pane that owns it.
* **Batching**: the reader thread reads up to 64 KiB at a time and decodes
  UTF-8 incrementally (an incomplete trailing sequence is carried over), so the
  UI always gets valid strings and never splits a character.

```ts
// src/ipc/types.ts (mirrors glide_core::blocks::SessionEvent)
type SessionEvent =
  | { type: "promptReady"; cwd: string | null }
  | { type: "blockStarted"; blockId: number; command: string; cwd: string | null; startedAt: number }
  | { type: "output"; blockId: number | null; data: string }   // null = raw mode / no block
  | { type: "blockFinished"; blockId: number; exitCode: number | null; durationMs: number }
  | { type: "integrationDetected" }
  | { type: "exited"; code: number | null };
```

| Command | Purpose |
| --- | --- |
| `pty_spawn({shell?, cwd?, cols, rows}, channel) → sessionId` | start a shell |
| `pty_write(sessionId, data)` | raw keystrokes (raw mode / running block) |
| `pty_run_command(sessionId, command)` | submit from the editor |
| `pty_resize(sessionId, cols, rows)` / `pty_kill(sessionId)` | |
| `complete({line, cursor, cwd}) → Completion[]` | autocomplete |
| `history_search({query, cwd?, status?, limit}) → HistoryEntry[]` | |
| `ai_generate_command`, `ai_explain_error`, `ai_set_key`, `ai_has_key` | |
| `assess_risk(command) → Risk[]` | |
| `themes_list() → Theme[]` | built-in + `~/.config/glide/themes/*.toml` |
| `kv_get(key)`, `kv_set(key, value)` | settings + session layout |

## 5. Storage

SQLite at `<data_dir>/glide/glide.db`:

* `history(id, command, cwd, exit_code, started_at, duration_ms, output, session)`
  plus an FTS5 index over `command` and ANSI-stripped `output` (capped per row).
* `kv(key, value)` — settings and the saved layout (tabs, splits, cwd per pane).
* `workflows(id, name, command, description)` — saved parameterised commands.

## 6. Performance notes

* Blocks use xterm's DOM renderer: they are small, and in testing the WebGL
  renderer drew nothing in a running block. The raw-mode terminal uses WebGL.
  A running block's terminal is as tall as the PTY, so full-screen programs
  draw at the size they expect, and is clipped to its content; a finished
  block shrinks to its content.
* Planned: create a block's xterm only while it is on screen; offscreen
  blocks keep just their text.
* Animations are CSS transitions under 120 ms and never run on the input path.
* The editor is CodeMirror 6: it handles typing without React re-renders.

## 7. Decisions and trade-offs

* **CodeMirror 6 for the input editor** instead of a hand-rolled textarea:
  about 150 KB more JS, but multi-line editing, mouse selection, standard
  shortcuts, bracket matching and a completion dropdown work correctly out of
  the box.
* **One xterm per block** instead of one shared grid: simple to build, and
  blocks can be copied, collapsed and re-run on their own. The cost (memory per
  block) is handled by creating views only for blocks on screen. A custom
  Rust-side grid would be the long-term path to 100k+ lines with lower memory.
* **Bracketed paste for submission**: multi-line commands arrive as one unit in
  zsh, fish and bash ≥ 5.1. Older bash gets the command line by line.
