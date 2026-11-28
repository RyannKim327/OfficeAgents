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

fn paint_wall(
    rows: &mut [Vec<Span<'static>>],
    y_range: (usize, usize),
    x_range: (usize, usize),
    glyph: char,
    style: Style,
    horizontal_fill: char,
) {
    let (y_start, y_end) = y_range;
    let (x_start, x_end) = x_range;
    for y in y_start..y_end {
        for x in x_start..x_end {
            let ch = if y > y_start {
                ' '
            } else if x == x_start {
                glyph
            } else {
                horizontal_fill
            };
            set_cell(rows, y, x, ch, style);
        }
    }
}

fn paint_symbol(
    rows: &mut [Vec<Span<'static>>],
    y_range: (usize, usize),
    x_range: (usize, usize),
    symbol: char,
    style: Style,
    decor: bool,
) {
    let (y_start, y_end) = y_range;
    let (x_start, x_end) = x_range;
    let floor_style = Style::default().fg(Color::DarkGray).bg(Color::Black);
    let width = symbol.width().unwrap_or(1).max(1);

    for y in y_start..y_end {
        if width > 1 && x_start + width <= rows[y].len() {
            set_cell(rows, y, x_start, symbol, style);
            for x in x_start + width..x_end {
                set_cell(rows, y, x, FLOOR, floor_style);
            }
        } else {
            let ch = if width > 1 { FLOOR } else { symbol };
            for x in x_start..x_end {
                set_cell(rows, y, x, ch, style);
            }
        }
        if decor && y > y_start {
            for x in x_start..x_end {
                set_cell(rows, y, x, FLOOR, floor_style);
            }
        }
    }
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

    let label_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let mut rows: Vec<Vec<Span<'static>>> =
        vec![vec![Span::raw(" "); area.width as usize]; area.height as usize];

    for world_y in 0..WORLD_H {
        let y_start = span_start(world_y, WORLD_H - 1, area.height - 1);
        let y_end = span_end(world_y, WORLD_H - 1, area.height - 1).min(area.height);
        if y_start >= y_end {
            continue;
        }

        let mut label_until = -1i16;
        for world_x in 0..WORLD_W {
            if world_x <= label_until {
                continue;
            }
            let x_start = span_start(world_x, WORLD_W - 1, area.width - 1);
            let x_end = span_end(world_x, WORLD_W - 1, area.width - 1).min(area.width);
            if x_start >= x_end {
                continue;
            }

            if let Some(label) = app.world.label_at((world_x, world_y)) {
                let length = label.chars().count() as i16;
                label_until = world_x + length - 1;
                for (offset, ch) in label.chars().enumerate() {
                    let sx = x_start + offset as u16;
                    if sx >= area.width {
                        break;
                    }
                    rows[y_start as usize][sx as usize] = Span::styled(ch.to_string(), label_style);
                }
            } else {
                let (symbol, style) = app.world.symbol_at((world_x, world_y));
                if app.world.is_wall((world_x, world_y)) {
                    let horizontal = app.world.wall_horizontal_fill((world_x, world_y));
                    paint_wall(
                        &mut rows,
                        (y_start as usize, y_end as usize),
                        (x_start as usize, x_end as usize),
                        symbol,
                        style,
                        horizontal,
                    );
                } else {
                    paint_symbol(
                        &mut rows,
                        (y_start as usize, y_end as usize),
                        (x_start as usize, x_end as usize),
                        symbol,
                        style,
                        symbol != FLOOR,
                    );
                }
            }
        }
    }

    let talk_target = Some(app.task_target());
    for actor in &app.actors {
        if let Some((x, y)) = screen_pos(actor.pos, area) {
            let mut style = Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD);
            if talk_target == Some(actor.id) {
                style = style.fg(Color::Black).bg(Color::Gray);
            }
            set_cell(
                &mut rows,
                y as usize,
                x as usize,
                actor.display_glyph(),
                style,
            );
        }
    }
    if let Some((x, y)) = screen_pos(app.player, area) {
        set_cell(
            &mut rows,
            y as usize,
            x as usize,
            '👤',
            Style::default()
                .fg(Color::Black)
                .bg(Color::White)
                .add_modifier(Modifier::BOLD),
        );
    }

    for x in 0..area.width as usize {
        let mut previous_wall = false;
        for row in rows.iter_mut().take(area.height as usize) {
            let cell = &mut row[x];
            let is_wall = matches!(cell.content.as_ref(), "│" | "─");
            if is_wall && previous_wall {
                *cell = Span::raw(" ");
                previous_wall = false;
            } else {
                previous_wall = is_wall;
            }
        }
    }

    let lines: Vec<Line> = rows.into_iter().map(Line::from).collect();
    frame.render_widget(Paragraph::new(lines), area);

    for actor in &app.actors {
        let Some(bubble) = &actor.bubble else {
            continue;
        };
        let Some((x, y)) = screen_pos(actor.pos, area) else {
            continue;
        };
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

fn world_to_screen(value: i16, world_max: i16, screen_max: u16) -> i32 {
    if world_max == 0 {
        return 0;
    }
    i32::from(value) * i32::from(screen_max) / i32::from(world_max)
}

fn span_start(world: i16, world_max: i16, screen_max: u16) -> u16 {
    world_to_screen(world, world_max, screen_max).clamp(0, i32::from(screen_max)) as u16
}

fn span_end(world: i16, world_max: i16, screen_max: u16) -> u16 {
    (world_to_screen(world + 1, world_max, screen_max).clamp(0, i32::from(screen_max) + 1)) as u16
}

fn screen_pos(pos: Pos, area: Rect) -> Option<(u16, u16)> {
    let x = world_to_screen(pos.0, WORLD_W - 1, area.width.saturating_sub(1));
    let y = world_to_screen(pos.1, WORLD_H - 1, area.height.saturating_sub(1));
    if !(0..i32::from(area.width)).contains(&x) || !(0..i32::from(area.height)).contains(&y) {
        return None;
    }
    Some((area.x + x as u16, area.y + y as u16))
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
        assert_eq!(buffer[(boundary - 1, 0)].symbol(), "─");
        assert_ne!(buffer[(boundary, 0)].symbol(), "█");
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
    fn vertical_wall_spans_are_single() {
        let mut terminal = Terminal::new(TestBackend::new(80, 40)).unwrap();
        let (app, _rx) = App::new(Config::default());
        terminal.draw(|frame| draw(frame, &app)).unwrap();

        let buffer = terminal.backend().buffer();
        let mut found = false;
        for x in 0..64.min(buffer.area.width) {
            for y in 0..buffer.area.height.saturating_sub(1) {
                if buffer[(x, y)].symbol() == "│" {
                    found = true;
                    assert_ne!(buffer[(x, y + 1)].symbol(), "│");
                    assert_ne!(buffer[(x, y + 1)].symbol(), "─");
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn office_walls_reach_the_terminal_edges() {
        assert_eq!(span_start(0, WORLD_W - 1, 79), 0);
        assert_eq!(span_end(WORLD_W - 1, WORLD_W - 1, 79), 80);
        assert_eq!(span_start(0, WORLD_H - 1, 23), 0);
        assert_eq!(span_end(WORLD_H - 1, WORLD_H - 1, 23), 24);
        assert_eq!(
            screen_pos((WORLD_W - 1, WORLD_H - 1), Rect::new(0, 0, 80, 24)),
            Some((79, 23))
        );
    }

    #[test]
    fn every_visible_world_cell_has_a_screen_span() {
        for world in 0..WORLD_W {
            assert!(span_end(world, WORLD_W - 1, 79) > span_start(world, WORLD_W - 1, 79));
        }
        for world in 0..WORLD_H {
            assert!(span_end(world, WORLD_H - 1, 23) > span_start(world, WORLD_H - 1, 23));
        }
    }
}

