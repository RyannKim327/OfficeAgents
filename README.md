# Office Agents

A terminal TUI that simulates a small AI office in an isometric 3D-style view. You play the owner, walking through the floor plan while agents work, take coffee/cafeteria breaks, chat, and run tasks through [opencode](https://opencode.ai).

The simulation is visual and interactive; real replies come from `opencode run` using the credentials already available in your terminal. The app never reads, stores, or prints API keys.

## Requirements

- A recent Rust toolchain supporting edition 2024.
- `opencode` installed on `PATH`, or a custom binary set with `--opencode-bin` / `OFFICE_OPENCODE_BIN`.
- An authenticated opencode terminal session.

Persona prompts live in `.opencode/agents/*.md` (researcher, programmer, designer, QA, writer, staff). The app passes the matching agent name to opencode for each actor.

## Run

```bash
cargo run
```

Show all options:

```bash
cargo run -- --help
```

Common options:

```bash
cargo run -- --model provider/model
cargo run -- --agent office-writer
cargo run -- --workdir /path/to/project
cargo run -- --no-auto
cargo run -- --auto-interval 60 --tick-ms 120
```

Environment variables: `OPENCODE_MODEL`, `OPENCODE_AGENT`, `OFFICE_OPENCODE_BIN`, `OFFICE_WORKDIR`, `OFFICE_AUTO_INTERVAL`, `OFFICE_TICK_MS`, `OFFICE_NO_AUTO`.

By default, agents work in the folder you launch the app from. Use `--workdir` (or `OFFICE_WORKDIR`) to point them at a different project; relative paths are resolved from the launch folder.

## Controls

| Key | Action |
| --- | --- |
| `WASD` / arrows | Move the owner |
| `T` | Call the team, then type a task that one agent carries out in the project folder |
| `E` | Meet two available people in your current room, or speak into an active meeting |
| `Space` | Direct message Malfoid the secretary |
| `U` | Ask Malfoid for a progress update, including pending approvals |
| `Y` | Approve the oldest waiting task directly |
| `P` | Show todo lists and approval-waiting tasks for staff in your current room |
| `I` | Toggle the staff roster overlay |
| `?` | Toggle help |
| `Enter` | Send the typed message |
| `Esc` | Cancel input or close an overlay |
| `Q` | Quit |

The bottom bar always shows the shortcuts. Activity log lines scroll with the mouse wheel.

## Office behavior

- The owner starts in the owner office, which is reachable only through the meeting room.
- Core staff (Ada, Byte, the original team, Malfoid, and the office manager) can be called to the meeting room with `T`.
- Later random staff stay in their own rooms but take turns visiting the cafeteria.
- `E` is room-local: it only starts a conversation between people in the room the owner is standing in.
- Staff show random idle bubbles, including rants and coffee/tea breaks.
- Todo lists start with a role-specific task and grow when the owner assigns work. A task is removed from the todo list when the agent reports it finished.
- Tasks containing words like “approval”, “approve”, “sign off”, or “permission” are queued for approval instead of being started. Press `Y` to approve the oldest one directly, or send `approve` to Malfoid with `Space` to approve through your secretary. `U` reports pending approvals, and `P` marks them with `[approval]`.

## How agent calls work

`src/opencode.rs` spawns `opencode run --format json`, applies `--model` and `--dir <project folder>`, and streams JSON lines back into the TUI. Replies are shown as actor bubbles and activity-log entries.

Casual office chats use the persona agents in `.opencode/agents/` and cannot touch files. Assigned work (typed with `T` or sent as a direct message with `Space`) runs as a real task: a fresh session with opencode's default agent, tool use enabled and permissions auto-approved, working only in the project folder. For example, typing `add LICENSE` with `T` makes the agent create that file in the project; it then reports what changed. A team task is executed by one agent at a time to avoid conflicting edits, while direct messages are executed by the person you message. Approved tasks are executed too.

## Project layout

- `src/main.rs` — terminal setup, async event loop.
- `src/app.rs` — key handling, meetings, tasks, scheduling, agent events.
- `src/actors.rs` — actor roster, states, bubbles, movement, todo lists.
- `src/world.rs` — floor plan, doors, rooms, decor, pathfinding.
- `src/ui.rs` — isometric map, activity panel, overlays, footer.
- `src/config.rs` — CLI and environment configuration.
- `src/opencode.rs` — opencode process integration.
- `.opencode/agents/` — persona prompts.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## License

MIT. See [LICENSE](LICENSE).
