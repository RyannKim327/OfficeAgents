use crate::{
    actors::{Actor, ActorState},
    app::App,
    world::{FLOOR, Pos, WORLD_H, WORLD_W},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, List, ListItem, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthChar;

fn set_cell(rows: &mut [Vec<Span<'static>>], y: usize, x: usize, ch: char, style: Style) {
    if y >= rows.len() || x >= rows[y].len() {
        return;
    }
    let width = ch.width().unwrap_or(1).max(1);
    if x + width > rows[y].len() {
        rows[y][x] = Span::raw(" ");
        return;
    }
    rows[y][x] = Span::styled(ch.to_string(), style);
    for extra in 1..width {
        rows[y][x + extra] = Span::raw("");
    }
}

const TILE_COLS: i16 = 2;
const WALL_HEIGHT: i16 = 2;

struct IsoView {
    x_scale: f32,
    y_scale: f32,
    y_shift: i16,
    width: i16,
    height: i16,
}

impl IsoView {
    fn new(area: Rect) -> Self {
        let span = (WORLD_W + WORLD_H) as f32;
        let width = area.width as i16;
        let height = area.height as i16;
        Self {
            x_scale: (width - TILE_COLS).max(1) as f32 / span,
            y_scale: (height - WALL_HEIGHT - 4).max(1) as f32 / span,
            y_shift: WALL_HEIGHT + 1,
            width,
            height,
        }
    }

    fn project(&self, pos: Pos) -> (i16, i16) {
        let x = ((pos.0 + pos.1) as f32 * self.x_scale).round() as i16;
        let y = ((WORLD_W - 1 - pos.0 + pos.1) as f32 * self.y_scale).round() as i16 + self.y_shift;
        (x, y)
    }
}

struct Draw {
    depth: i32,
    order: i32,
    x: i16,
    y: i16,
    ch: char,
    style: Style,
}

fn push(draws: &mut Vec<Draw>, depth: i32, order: i32, x: i16, y: i16, ch: char, style: Style) {
    draws.push(Draw {
        depth,
        order,
        x,
        y,
        ch,
        style,
    });
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().fg(Color::White).bg(Color::Black)),
        area,
    );

    let log_width = activity_width(area.width);
    let map_area = Rect::new(area.x, area.y, area.width - log_width, area.height);
    draw_map(frame, map_area, app);
    draw_activity(frame, area, app, log_width);

    if app.info {
        draw_info(frame, area, app, log_width);
    }
    if app.todos {
        draw_todos(frame, area, app, log_width);
    }
    if app.help {
        draw_help(frame, area);
    }
    if app.chat.is_some() {
        draw_chat(frame, area, app);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let model = app.cfg.model.as_deref().unwrap_or("opencode default");
    let auto = if app.cfg.no_auto {
        "off".to_string()
    } else {
        format!("{}s", app.cfg.auto_interval.as_secs())
    };
    let line = Line::from(vec![
        Span::styled(
            " Agent Office ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" model: {model}  ·  auto: {auto}  ·  auth: terminal opencode "),
            Style::default().fg(Color::Gray).bg(Color::Black),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let hint = if app.chat.is_some() {
        " Enter: send   Esc: cancel   Backspace: delete ".to_string()
    } else {
        format!(
            " WASD move · T task · E meeting · Y approve · U update · P todos · Space DM · I info · ? help | {} ",
            if app.conversation.is_some() {
                "meeting"
            } else {
                "quiet"
            }
        )
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint,
            Style::default()
                .fg(Color::Black)
                .bg(Color::White)
                .add_modifier(Modifier::BOLD),
        ))),
        area,
    );
}

fn draw_map(frame: &mut Frame, area: Rect, app: &App) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let view = IsoView::new(area);
    let floor_style = Style::default().fg(Color::DarkGray).bg(Color::Black);
    let cap_style = Style::default().fg(Color::Gray).bg(Color::Black);
    let face_style = Style::default()
        .fg(Color::DarkGray)
        .bg(Color::Black)
        .add_modifier(Modifier::BOLD);
    let mut draws = Vec::new();

    for world_y in 0..WORLD_H {
        for world_x in 0..WORLD_W {
            let pos = (world_x, world_y);
            let (sx, sy) = view.project(pos);
            let depth = i32::from(world_x + world_y);

            if app.world.is_wall(pos) {
                let horizontal = app.world.wall_horizontal_fill(pos) == '─';
                let (cap, left, right) = if horizontal {
                    ('▄', '█', '█')
                } else {
                    ('▀', '▐', '▌')
                };
                push(&mut draws, depth, 2, sx, sy - WALL_HEIGHT, cap, cap_style);
                push(
                    &mut draws,
                    depth,
                    2,
                    sx + 1,
                    sy - WALL_HEIGHT,
                    cap,
                    cap_style,
                );
                push(&mut draws, depth, 3, sx, sy - 1, left, face_style);
                push(&mut draws, depth, 3, sx + 1, sy - 1, right, face_style);
                continue;
            }

            push(&mut draws, depth, 0, sx, sy, '·', floor_style);
            push(&mut draws, depth, 0, sx + 1, sy, '·', floor_style);
            let (symbol, style) = app.world.symbol_at(pos);
            if symbol != FLOOR {
                push(&mut draws, depth, 1, sx, sy - 1, symbol, style);
            }
        }
    }

    let talk_target = Some(app.task_target());
    for actor in &app.actors {
        let (sx, sy) = view.project(actor.pos);
        let mut style = Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD);
        if talk_target == Some(actor.id) {
            style = style.fg(Color::Black).bg(Color::Gray);
        }
        push(
            &mut draws,
            i32::from(actor.pos.0 + actor.pos.1) + 2,
            4,
            sx,
            sy - 2,
            actor.display_glyph(),
            style,
        );
    }
    let (px, py) = view.project(app.player);
    push(
        &mut draws,
        i32::from(app.player.0 + app.player.1) + 2,
        4,
        px,
        py - 2,
        '👤',
        Style::default()
            .fg(Color::Black)
            .bg(Color::White)
            .add_modifier(Modifier::BOLD),
    );

    draws.sort_by_key(|draw| (draw.depth, draw.order));
    let mut rows: Vec<Vec<Span<'static>>> =
        vec![vec![Span::raw(" "); area.width as usize]; area.height as usize];
    for draw in draws {
        if draw.x < 0 || draw.y < 0 || draw.x >= view.width || draw.y >= view.height {
            continue;
        }
        set_cell(
            &mut rows,
            draw.y as usize,
            draw.x as usize,
            draw.ch,
            draw.style,
        );
    }

    let label_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    for world_y in 0..WORLD_H {
        for world_x in 0..WORLD_W {
            let Some(label) = app.world.label_at((world_x, world_y)) else {
                continue;
            };
            let (sx, sy) = view.project((world_x, world_y));
            let length = label.chars().count() as i16;
            let label_x = sx.clamp(0, view.width.saturating_sub(length));
            let label_y = (sy - WALL_HEIGHT - 1).clamp(1, view.height.saturating_sub(2));
            for (offset, ch) in label.chars().enumerate() {
                set_cell(
                    &mut rows,
                    label_y as usize,
                    (label_x + offset as i16) as usize,
                    ch,
                    label_style,
                );
            }
        }
    }

    let lines: Vec<Line> = rows.into_iter().map(Line::from).collect();
    frame.render_widget(Paragraph::new(lines), area);

    for actor in &app.actors {
        let Some(bubble) = &actor.bubble else {
            continue;
        };
        let (sx, sy) = view.project(actor.pos);
        let x = area.x + sx.max(0) as u16;
        let y = area.y + (sy - 2).max(0) as u16;
        let width = area.width.min(34);
        let text_width = width.saturating_sub(2) as usize;
        let height = if bubble.text.chars().count() > text_width {
            4
        } else {
            3
        };
        let height = height.min(area.height);
        if width == 0 || height == 0 {
            continue;
        }
        let right = area.x + area.width;
        let bottom = area.y + area.height;
        let bubble_x = x
            .saturating_add(1)
            .clamp(area.x, right.saturating_sub(width));
        let bubble_y = y
            .saturating_sub(height)
            .clamp(area.y, bottom.saturating_sub(height));
        let rect = Rect::new(bubble_x, bubble_y, width, height);
        frame.render_widget(Clear, rect);
        let mut border_style = Style::default().fg(Color::Gray);
        if bubble.error {
            border_style = border_style
                .fg(Color::White)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED);
        }
        let widget = Paragraph::new(bubble.text.clone())
            .style(Style::default().fg(Color::White).bg(Color::Black))
            .wrap(Wrap { trim: true })
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .title(actor.name)
                    .border_style(border_style),
            );
        frame.render_widget(widget, rect);
    }

    draw_shortcut_bar(frame, area);
}

fn draw_shortcut_bar(frame: &mut Frame, area: Rect) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let rect = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
    let text = " WASD·T task·E meet·Y appr·U upd·P todo·Space msg·I info·? help·Q ";
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            text,
            Style::default()
                .fg(Color::Black)
                .bg(Color::White)
                .add_modifier(Modifier::BOLD),
        ))),
        rect,
    );
}

fn activity_width(available: u16) -> u16 {
    let min_total = WORLD_W as u16 + 12;
    if available < min_total {
        return 0;
    }
    available.clamp(20, 34).min(available - WORLD_W as u16)
}

fn short_role(role: &str) -> &str {
    match role {
        "Researcher" => "rsch",
        "Programmer" => "prog",
        "Designer" => "des",
        "Writer" => "wrt",
        "QA" => "qa",
        "UX Designer" => "ux",
        "Backend Engineer" => "be",
        "DevOps Engineer" => "dev",
        "Engineering Manager" => "mgr",
        "Product Manager" => "pm",
        "Data Analyst" => "data",
        "Security Engineer" => "sec",
        "Test Engineer" => "test",
        "QA Automation" => "auto",
        "Engineer" => "eng",
        "Customer Support" => "sup",
        "People Ops" => "ppl",
        _ => role,
    }
}

fn short_room(room: &str) -> &str {
    match room {
        "reception" => "rcpt",
        "meeting room" => "mtg",
        "research lab" => "lab",
        "owner office" => "own",
        "engineering" => "eng",
        "UI/UX studio" => "ui",
        "QA test" => "qa",
        "documentation" => "doc",
        "reception + research" => "r&d",
        "cafeteria" => "cafe",
        "pentest lab" => "pent",
        "hallway" => "hall",
        _ => room,
    }
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let measure = |text: &str| {
        text.chars()
            .map(|ch| ch.width().unwrap_or(0).max(1))
            .sum::<usize>()
    };
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let word_width = measure(word);
            if current.is_empty() && word_width <= width {
                current.push_str(word);
                continue;
            }
            if !current.is_empty() && measure(&current) + 1 + word_width <= width {
                current.push(' ');
                current.push_str(word);
                continue;
            }
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut chunk = String::new();
            let mut chunk_width = 0;
            for ch in word.chars() {
                let ch_width = ch.width().unwrap_or(0).max(1);
                if chunk_width + ch_width > width && !chunk.is_empty() {
                    lines.push(std::mem::take(&mut chunk));
                    chunk_width = 0;
                }
                chunk.push(ch);
                chunk_width += ch_width;
            }
            current = chunk;
        }
        lines.push(current);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn draw_activity(frame: &mut Frame, area: Rect, app: &App, width: u16) {
    if width == 0 || area.height < 6 {
        return;
    }

    let rect = Rect::new(area.x + area.width - width, area.y, width, area.height);
    frame.render_widget(Clear, rect);
    let title = if app.log_scroll > 0 {
        format!(" Activity ↑{} ", app.log_scroll)
    } else {
        " Activity ".to_string()
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(title)
        .border_style(Style::default().fg(Color::Gray));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let staff_height = app
        .actors
        .len()
        .min(inner.height.saturating_sub(3) as usize);
    let log_height = inner.height.saturating_sub(staff_height as u16 + 1) as usize;
    let chunks = Layout::vertical([
        Constraint::Length(staff_height as u16),
        Constraint::Length(1),
        Constraint::Length(log_height as u16),
    ])
    .split(inner);

    let staff: Vec<Line> = app
        .actors
        .iter()
        .take(staff_height)
        .map(|actor| {
            let room = short_room(app.world.room_at(actor.pos).unwrap_or("off map"));
            let label = if width >= 24 {
                format!("{}: {}|{}", actor.name, actor.role, room)
            } else {
                let name: String = actor.name.chars().take(3).collect();
                format!("{}:{}|{}", name, short_role(actor.role), room)
            };
            Line::from(Span::styled(label, Style::default().fg(actor.color)))
        })
        .collect();
    frame.render_widget(Paragraph::new(staff), chunks[0]);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "────────",
            Style::default().fg(Color::DarkGray),
        ))),
        chunks[1],
    );

    let mut groups: Vec<Vec<Line>> = Vec::new();
    let mut used = 0;
    for message in app.log.iter().skip(app.log_scroll) {
        let wrapped = wrap_text(message, inner.width as usize);
        if used + wrapped.len() > log_height {
            break;
        }
        used += wrapped.len();
        let style = if message.starts_with("You") || message.starts_with('!') {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        groups.push(
            wrapped
                .into_iter()
                .map(|segment| Line::from(Span::styled(segment, style)))
                .collect(),
        );
    }
    let mut lines: Vec<Line> = groups.into_iter().rev().flatten().collect();
    while lines.len() < log_height {
        lines.insert(0, Line::from(""));
    }
    frame.render_widget(Paragraph::new(lines), chunks[2]);
}

fn draw_info(frame: &mut Frame, area: Rect, app: &App, reserved: u16) {
    let available = area.width.saturating_sub(reserved);
    let width = popup_width(available, 30, 54);
    let height = area.height.saturating_sub(2);
    if width == 0 || height == 0 {
        return;
    }

    let rect = Rect::new(
        area.x + available.saturating_sub(width),
        area.y + 1,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(" Office info ")
        .border_style(Style::default().fg(Color::Gray));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let roster_height = inner.height.saturating_sub(2);
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(roster_height),
        Constraint::Length(1),
    ])
    .split(inner);

    draw_header(frame, chunks[0], app);

    let items: Vec<ListItem> = app
        .actors
        .iter()
        .map(|actor| roster_item(actor, app))
        .collect();
    frame.render_widget(List::new(items), chunks[1]);

    draw_footer(frame, chunks[2], app);
}

fn draw_todos(frame: &mut Frame, area: Rect, app: &App, reserved: u16) {
    let available = area.width.saturating_sub(reserved);
    let width = popup_width(available, 34, 62);
    let height = area.height.saturating_sub(2);
    if width == 0 || height == 0 {
        return;
    }

    let rect = Rect::new(
        area.x + available.saturating_sub(width),
        area.y + 1,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    let room = app.world.room_at(app.player).unwrap_or("this area");
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(format!(" Todo lists — {room} "))
        .border_style(Style::default().fg(Color::Gray));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let items: Vec<ListItem> = app
        .actors
        .iter()
        .filter(|actor| app.world.room_at(actor.pos) == Some(room))
        .flat_map(|actor| {
            let header = ListItem::new(Line::from(Span::styled(
                format!("{} ({})", actor.name, actor.role),
                Style::default()
                    .fg(actor.color)
                    .add_modifier(Modifier::BOLD),
            )));
            let mut rows = vec![header];
            for task in &actor.pending_approvals {
                rows.push(ListItem::new(Line::from(format!("  ? {task} [approval]"))));
            }
            if actor.todo.is_empty() && actor.pending_approvals.is_empty() {
                rows.push(ListItem::new("  • nothing queued"));
            } else {
                for task in &actor.todo {
                    rows.push(ListItem::new(Line::from(format!("  • {task}"))));
                }
            }
            rows
        })
        .collect();
    frame.render_widget(List::new(items), inner);
}

fn roster_item(actor: &Actor, app: &App) -> ListItem<'static> {
    let state_style = match actor.state {
        ActorState::Idle => Style::default().fg(Color::DarkGray),
        ActorState::Working => Style::default().fg(Color::Gray),
        ActorState::Walking => Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::UNDERLINED),
        ActorState::Talking => Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
        ActorState::Thinking => Style::default()
            .fg(Color::Gray)
            .add_modifier(Modifier::REVERSED),
        ActorState::Drinking => Style::default().fg(Color::LightYellow),
    };
    let name_style = Style::default()
        .fg(actor.color)
        .add_modifier(Modifier::BOLD);
    let room = app.world.room_at(actor.pos).unwrap_or("off map");
    ListItem::new(vec![
        Line::from(vec![
            Span::styled(format!("{} ", actor.display_glyph()), name_style),
            Span::styled(format!("{:<9}", actor.name), name_style),
            Span::styled(
                format!(" {:<18}", actor.role),
                Style::default().fg(Color::Gray),
            ),
            Span::styled(actor.state_label(), state_style),
        ]),
        Line::from(Span::styled(
            format!("    at {room}"),
            Style::default().fg(Color::DarkGray),
        )),
    ])
}

fn draw_chat(frame: &mut Frame, area: Rect, app: &App) {
    let Some(chat) = &app.chat else {
        return;
    };
    let actor = &app.actors[chat.target];
    let title = if chat.meeting {
        let participants = app
            .conversation
            .map(|conv| {
                format!(
                    "{} / {}",
                    app.actors[conv.from].name, app.actors[conv.to].name
                )
            })
            .unwrap_or_else(|| "agents".to_string());
        format!(" Meeting: {participants} ")
    } else {
        match chat.room {
            Some(room) => format!(" {room}: {} ({}) ", actor.name, actor.role),
            None => format!(" Talk to {} ({}) ", actor.name, actor.role),
        }
    };
    let width = popup_width(area.width, 24, 66);
    let height = 7u16.min(area.height);
    if width == 0 || height == 0 {
        return;
    }
    let x = (area.width - width) / 2;
    let y = (area.height - height) / 2;
    let rect = Rect::new(x, y, width, height);
    frame.render_widget(Clear, rect);
    let widget = Paragraph::new(format!("> {}▌", chat.input))
        .style(Style::default().fg(Color::White).bg(Color::Black))
        .block(
            Block::bordered()
                .border_type(BorderType::Double)
                .title(title)
                .title_bottom(" Enter: send   Esc: cancel ")
                .border_style(if chat.meeting {
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                }),
        );
    frame.render_widget(widget, rect);
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let width = popup_width(area.width, 24, 76);
    let height = 20u16.min(area.height);
    if width == 0 || height == 0 {
        return;
    }
    let x = (area.width - width) / 2;
    let y = (area.height - height) / 2;
    let rect = Rect::new(x, y, width, height);
    frame.render_widget(Clear, rect);
    let body = vec![
        Line::from("You are the owner. Walk into an office and give its staff a task."),
        Line::from("WASD / arrows  Move around the office"),
        Line::from("T             Call the team and give everyone the typed task"),
        Line::from("E             Meet two people in your current room, or join a meeting"),
        Line::from("I             Toggle staff roster with each actor's current location"),
        Line::from("U             Ask Malfoid for a progress update"),
        Line::from("Y             Approve the oldest waiting task directly"),
        Line::from("P             Show todo lists for the staff in your current room"),
        Line::from("Space         Direct message Malfoid ('approve' approves a waiting task)"),
        Line::from("Enter         Send your message"),
        Line::from("Esc           Cancel input or close this help"),
        Line::from("Q             Leave the office"),
        Line::from(""),
        Line::from("Pentest sits where the cafeteria was; cafeteria now shares reception."),
        Line::from("Staff take turns visiting the cafeteria; the manager walks between rooms."),
        Line::from("E meets only people in your room; T calls the team to assign one task to all."),
        Line::from("You are 👤. People use human emojis: 🏃 walking, 🤔 thinking, 😰 stressed."),
        Line::from("☕ and 💻 occupy two cells."),
        Line::from("Activity staff lines read name: role|room; logs scroll at the bottom."),
        Line::from("The Activity panel on the right shows what you and the agents do."),
        Line::from("Assigned tasks are performed with tools in the current project folder."),
        Line::from("The office manager walks to coworkers and asks for updates."),
        Line::from("Your meeting messages reach the next speaker in turn."),
        Line::from("Replies come from opencode using your terminal credentials."),
    ];
    let widget = Paragraph::new(body).wrap(Wrap { trim: true }).block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .title(" Help ")
            .border_style(Style::default().fg(Color::Gray)),
    );
    frame.render_widget(widget, rect);
}

fn popup_width(available: u16, min: u16, max: u16) -> u16 {
    if available < min {
        available
    } else {
        available.clamp(min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::App, config::Config};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn room_labels_are_not_duplicated_when_scaled() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        let copies: usize = rows
            .iter()
            .map(|row| row.matches("ENGINEERING").count())
            .sum();
        assert_eq!(copies, 1);
        assert!(rows.iter().any(|row| row.contains("Activity")));
    }

    #[test]
    fn staff_roster_shows_current_locations() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (mut app, _rx) = App::new(Config::default());
        app.info = true;
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        assert!(rows.iter().any(|row| row.contains("at research lab")));
        assert!(rows.iter().any(|row| row.contains("at reception")));
    }

    #[test]
    fn scrolled_activity_log_hides_the_newest_entry() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (mut app, _rx) = App::new(Config::default());
        app.log.clear();
        app.log.push_front("older update".to_string());
        app.log.push_front("latest update".to_string());
        app.log_scroll = 1;
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        assert!(rows.iter().any(|row| row.contains("older update")));
        assert!(!rows.iter().any(|row| row.contains("latest update")));
    }

    #[test]
    fn office_walls_have_no_curved_glyphs() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let boundary = activity_width(80);
        let buffer = terminal.backend().buffer();
        for y in 0..buffer.area.height {
            for x in 0..boundary {
                assert!(
                    !matches!(buffer[(x, y)].symbol(), "╭" | "╮" | "╰" | "╯"),
                    "curved wall at ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn shortcut_bar_is_visible_at_the_bottom() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let y = buffer.area.height - 1;
        let bottom: String = (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        assert!(bottom.contains("WASD"), "bottom row: {bottom}");
        assert!(bottom.contains("Y appr"), "bottom row: {bottom}");
        assert!(bottom.contains("P todo"), "bottom row: {bottom}");
    }

    #[test]
    fn todo_overlay_shows_the_current_rooms_tasks() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (mut app, _rx) = App::new(Config::default());
        app.todos = true;
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
        }
        assert!(text.contains("Todo lists"), "overlay missing title");
        assert!(
            text.contains("prepare the owner's updates"),
            "overlay missing secretary todo"
        );
    }

    #[test]
    fn activity_panel_lists_actor_locations() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        assert!(rows.iter().any(|row| row.contains("Ada:rsch|lab")));
        assert!(rows.iter().any(|row| row.contains("Atl:eng|eng")));
    }

    #[test]
    fn activity_log_keeps_latest_activity_at_the_bottom() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (mut app, _rx) = App::new(Config::default());
        app.log.clear();
        app.log.push_front("older update".to_string());
        app.log.push_front("newest update".to_string());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        let older = rows.iter().position(|row| row.contains("older update"));
        let newest = rows.iter().position(|row| row.contains("newest update"));
        assert!(older.is_some_and(|older| newest.is_some_and(|newest| newest > older)));
    }

    #[test]
    fn office_ends_at_the_activity_panel() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let log_width = activity_width(80);
        assert!(log_width > 0);
        let boundary = 80 - log_width;
        let buffer = terminal.backend().buffer();
        assert!(matches!(buffer[(boundary, 1)].symbol(), "│" | "╭" | "╰"));
        assert_ne!(buffer[(boundary - 1, 1)].symbol(), "█");
    }

    #[test]
    fn wide_glyphs_reserve_two_screen_cells() {
        let mut terminal = Terminal::new(TestBackend::new(144, 50)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let mut found_player = false;
        let mut found_computer = false;
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width.saturating_sub(1) {
                match buffer[(x, y)].symbol() {
                    "👤" => {
                        found_player = true;
                        assert!(matches!(buffer[(x + 1, y)].symbol(), "" | " "));
                    }
                    "💻" => {
                        found_computer = true;
                        assert!(matches!(buffer[(x + 1, y)].symbol(), "" | " "));
                    }
                    _ => {}
                }
            }
        }
        assert!(found_player);
        assert!(found_computer);
    }

    #[test]
    fn wrapped_activity_messages_are_not_hidden() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (mut app, _rx) = App::new(Config::default());
        app.log.clear();
        app.log
            .push_front("The quick brown fox jumps over the lazy dog".to_string());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let rows: Vec<String> = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect()
            })
            .collect();
        for segment in ["The quick", "brown fox", "jumps over the", "lazy dog"] {
            assert!(
                rows.iter().any(|row| row.contains(segment)),
                "missing activity segment: {segment}"
            );
        }
    }

    #[test]
    fn walls_have_isometric_caps_and_faces() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let boundary = 80 - activity_width(80);
        let mut caps = 0;
        let mut faces = 0;
        for x in 0..boundary {
            for y in 0..buffer.area.height.saturating_sub(1) {
                match buffer[(x, y)].symbol() {
                    "▄" | "▀" => caps += 1,
                    "█" | "▐" | "▌" => faces += 1,
                    _ => {}
                }
            }
        }
        assert!(caps > 0, "no isometric wall caps");
        assert!(faces > 0, "no isometric wall faces");
    }

    #[test]
    fn isometric_projection_fits_the_map_area() {
        let area = Rect::new(0, 0, 80, 40);
        let view = IsoView::new(area);
        let (left, _) = view.project((0, 0));
        let (_, top) = view.project((WORLD_W - 1, 0));
        let (right, _) = view.project((WORLD_W - 1, WORLD_H - 1));
        let (_, bottom) = view.project((0, WORLD_H - 1));
        assert_eq!(left, 0);
        assert_eq!(top, view.y_shift);
        assert!(right < view.width - 1);
        assert!(bottom < view.height - 1);
    }

    #[test]
    fn isometric_view_looks_from_research_lab_toward_owner_office() {
        let view = IsoView::new(Rect::new(0, 0, 80, 40));
        let lab = view.project((5, 20));
        let owner = view.project((59, 3));
        assert!(owner.1 < lab.1, "owner office should be farther away");
        assert!(owner.0 > lab.0, "owner office should be to the right");
        assert!(view.project((10, 5)).0 > view.project((5, 5)).0);
        assert!(view.project((5, 10)).0 > view.project((5, 5)).0);
    }
}
