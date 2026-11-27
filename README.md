# Office Agents

A terminal TUI that simulates a small AI office. You play the owner, walking through a floor plan while agents work, take coffee/cafeteria breaks, chat, and run tasks through [opencode](https://opencode.ai).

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

`--workdir` is the directory opencode works in. This is how you can point agents at a real project when assigning documentation or implementation tasks.

## Controls

| Key | Action |
| --- | --- |
| `WASD` / arrows | Move the owner |
| `T` | Call the team to the meeting room, then type one task for everyone |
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
- Todo lists start with a role-specific task and grow when the owner assigns work.
- Tasks containing words like “approval”, “approve”, “sign off”, or “permission” are queued for approval instead of being started. Press `Y` to approve the oldest one directly, or send `approve` to Malfoid with `Space` to approve through your secretary. `U` reports pending approvals, and `P` marks them with `[approval]`.

## How agent calls work

`src/opencode.rs` spawns `opencode run --format json`, selects the persona with `--agent`, optionally applies `--model` and `--dir`, and streams JSON lines back into the TUI. Replies are shown as actor bubbles and activity-log entries. Session ids are reused so an actor can continue the same conversation.

This means you can assign tasks such as “write README for this project”, but the result is delivered as a chat reply. To write files, the agent prompt must explicitly ask for it and opencode must have permission in the selected workdir.

## Project layout

- `src/main.rs` — terminal setup, async event loop.
- `src/app.rs` — key handling, meetings, tasks, scheduling, agent events.
- `src/actors.rs` — actor roster, states, bubbles, movement, todo lists.
- `src/world.rs` — floor plan, doors, rooms, decor, pathfinding.
- `src/ui.rs` — map, activity panel, overlays, footer.
- `src/config.rs` — CLI and environment configuration.
- `src/opencode.rs` — opencode process integration.
- `.opencode/agents/` — persona prompts.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```
