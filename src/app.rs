use crate::{
    actors::{Actor, ActorState},
    config::Config,
    opencode::{AgentEvent, AskKind, AskRequest, spawn_ask},
    world::{COFFEE_STATIONS, Pos, World},
};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

const SECRETARY_ID: usize = 14;
const MANAGER_ID: usize = 16;
const TEAM_TASK_EXECUTOR: usize = 1;
const COFFEE_INTERVAL: Duration = Duration::from_secs(45);
const ROAM_INTERVAL: Duration = Duration::from_secs(12);
const CAFETERIA_INTERVAL: Duration = Duration::from_secs(18);
const CAFETERIA_VISIT: Duration = Duration::from_secs(30);
const MEETING_TABLE: Pos = (44, 2);
const RANDOM_STAFF_START: usize = 17;
const CHATTER_INTERVAL: Duration = Duration::from_secs(9);
const CHATTER_LINES: [&str; 6] = [
    "This queue never ends!",
    "Sipping coffee ☕",
    "Tea break, anyone?",
    "Three tickets left today.",
    "The hallway tree is lovely.",
    "We need more snacks in here.",
];

const SCENARIOS: &[(usize, usize, &str)] = &[
    (MANAGER_ID, 1, "the sprint backlog"),
    (MANAGER_ID, 2, "the design system"),
    (MANAGER_ID, 3, "the release notes"),
    (MANAGER_ID, 4, "the test coverage"),
    (MANAGER_ID, 10, "the threat model"),
    (MANAGER_ID, 11, "the pentest findings"),
    (MANAGER_ID, 0, "the research brief"),
    (MANAGER_ID, 9, "the roadmap"),
    (MANAGER_ID, 12, "the regression suite"),
    (MANAGER_ID, 13, "the automation flake"),
    (MANAGER_ID, 17, "the security checklist"),
    (MANAGER_ID, 21, "the build pipeline"),
    (MANAGER_ID, 27, "the cafeteria supplies"),
    (MANAGER_ID, 28, "the visitor log"),
    (MANAGER_ID, 25, "the lab equipment"),
    (MANAGER_ID, 19, "the meeting notes"),
];

pub struct Chat {
    pub target: usize,
    pub input: String,
    pub meeting: bool,
    pub broadcast: bool,
    pub room: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConvStage {
    Walking,
    WaitingFirst,
    WaitingSecond,
    Cooldown,
    Reporting,
}

#[derive(Clone, Copy, Debug)]
pub struct Conversation {
    pub from: usize,
    pub to: usize,
    topic: &'static str,
    stage: ConvStage,
    done_at: Option<Instant>,
}

pub struct App {
    pub cfg: Config,
    pub world: World,
    pub actors: Vec<Actor>,
    pub player: Pos,
    pub log: VecDeque<String>,
    pub log_scroll: usize,
    pub chat: Option<Chat>,
    pub help: bool,
    pub info: bool,
    pub todos: bool,
    pub should_quit: bool,
    pub next_auto: Instant,
    pub conversation: Option<Conversation>,
    meeting_messages: Vec<String>,
    task_queue: VecDeque<(usize, String)>,
    tx: mpsc::UnboundedSender<AgentEvent>,
    auto_index: usize,
    next_coffee: Instant,
    next_roam: Instant,
    next_cafeteria: Instant,
    cafeteria_index: usize,
    next_chatter: Instant,
    chatter_index: usize,
}

impl App {
    pub fn new(cfg: Config) -> (Self, mpsc::UnboundedReceiver<AgentEvent>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut log = VecDeque::new();
        log.push_front(
            "Welcome, owner. WASD moves, T assigns a task to the whole team, E meets staff in your room."
                .to_string(),
        );
        log.push_front(
            "The office manager walks between rooms; other staff take turns visiting the cafeteria."
                .to_string(),
        );
        log.push_front(
            "Press P to see the todo lists for everyone in the room you are standing in."
                .to_string(),
        );
        log.push_front("Agents use your existing opencode credentials.".to_string());
        log.push_front(format!("Working folder: {}", cfg.workdir.display()));
        log.push_front(
            "Malfoid, your secretary, brings you updates from the staff. Stand near your computer and press Space to call Malfoid."
                .to_string(),
        );

        (
            Self {
                cfg,
                world: World::new(),
                actors: Actor::office_staff(),
                player: (59, 3),
                log,
                log_scroll: 0,
                chat: None,
                help: false,
                info: false,
                todos: false,
                should_quit: false,
                next_auto: Instant::now() + Duration::from_secs(10),
                conversation: None,
                meeting_messages: Vec::new(),
                task_queue: VecDeque::new(),
                tx,
                auto_index: 0,
                next_coffee: Instant::now() + COFFEE_INTERVAL,
                next_roam: Instant::now() + ROAM_INTERVAL,
                next_cafeteria: Instant::now() + CAFETERIA_INTERVAL,
                cafeteria_index: 0,
                next_chatter: Instant::now() + CHATTER_INTERVAL,
                chatter_index: 0,
            },
            rx,
        )
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.chat.is_some() {
            self.handle_chat_key(key);
            return;
        }

        if self.help {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?')) {
                self.help = false;
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('?') => self.help = true,
            KeyCode::Char('i') | KeyCode::Char('I') => {
                self.info = !self.info;
                self.todos = false;
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.todos = !self.todos;
                self.info = false;
            }
            KeyCode::Char('u') | KeyCode::Char('U') => self.request_secretary_update(),
            KeyCode::Char('y') | KeyCode::Char('Y') => self.approve_pending_directly(),
            KeyCode::Esc => self.todos = false,
            KeyCode::Char('w') | KeyCode::Up => self.move_player(0, -1),
            KeyCode::Char('a') | KeyCode::Left => self.move_player(-1, 0),
            KeyCode::Char('s') | KeyCode::Down => self.move_player(0, 1),
            KeyCode::Char('d') | KeyCode::Right => self.move_player(1, 0),
            KeyCode::Char('t') | KeyCode::Char('T') => self.open_chat(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.handle_meeting(),
            KeyCode::Char(' ') => self.open_secretary_chat(),
            _ => {}
        }
    }

    pub fn tick(&mut self, now: Instant) {
        for actor in &mut self.actors {
            actor.tick(now);
        }

        if let Some(conv) = self.conversation {
            match conv.stage {
                ConvStage::Walking if self.actors[conv.from].path.is_empty() => {
                    let at_listener = self.world.room_at(self.actors[conv.from].pos)
                        == self.world.room_at(self.actors[conv.to].pos);
                    if !at_listener {
                        let spot = self.meeting_spot(self.actors[conv.to].pos);
                        self.actors[conv.from].go_to(&self.world, spot);
                    } else {
                        if let Some(active) = self.conversation.as_mut() {
                            active.stage = ConvStage::WaitingFirst;
                        }
                        self.actors[conv.from].busy = true;
                        self.actors[conv.from].state = ActorState::Thinking;
                        let recipient = self.actors[conv.to].name;
                        let room = self
                            .world
                            .room_at(self.actors[conv.to].pos)
                            .unwrap_or("the office");
                        let message = format!("Bring up {} with {}", conv.topic, recipient);
                        let req = self.request_for(
                            AskKind::AutoStart {
                                from: conv.from,
                                to: conv.to,
                            },
                            conv.from,
                            message,
                            format!("office-auto:{}", self.actors[conv.from].name),
                        );
                        spawn_ask(self.tx.clone(), self.cfg.clone(), req);
                        self.log(format!(
                            "{} reached {} in {} and started talking",
                            self.actors[conv.from].name, recipient, room
                        ));
                    }
                }
                ConvStage::Cooldown if now >= conv.done_at.unwrap_or(now) => {
                    self.begin_report();
                }
                ConvStage::Reporting => {
                    let at_secretary = self.world.room_at(self.actors[conv.from].pos)
                        == self.world.room_at(self.actors[SECRETARY_ID].pos);
                    if at_secretary {
                        self.complete_report(now);
                    } else if self.actors[conv.from].path.is_empty() {
                        let spot = self.meeting_spot(self.actors[SECRETARY_ID].pos);
                        self.actors[conv.from].go_to(&self.world, spot);
                    }
                }
                _ => {}
            }
        }

        for actor in &mut self.actors {
            if !actor.busy {
                actor.step(&self.world);
            }
        }

        let mut started_drinking = Vec::new();
        for actor in self.actors.iter_mut() {
            if let Some(until) = actor.coffee_until
                && actor.path.is_empty()
                && actor.state != ActorState::Drinking
            {
                let drinking_here = COFFEE_STATIONS.iter().any(|station| {
                    let dx = (station.0 - actor.pos.0).abs();
                    let dy = (station.1 - actor.pos.1).abs();
                    dx + dy <= 2
                });
                if drinking_here && now < until {
                    actor.state = ActorState::Drinking;
                    actor.set_bubble("Coffee break ☕".to_string(), 4, false);
                    started_drinking.push(actor.name);
                }
            }
        }
        for name in started_drinking {
            self.log(format!("{name} is taking coffee near the station."));
        }

        let mut returning = Vec::new();
        for (id, actor) in self.actors.iter().enumerate() {
            if let Some(until) = actor.cafeteria_until
                && now >= until
                && actor.path.is_empty()
            {
                returning.push((id, actor.desk, actor.name));
            }
        }
        for (id, desk, name) in returning {
            let actor = &mut self.actors[id];
            actor.cafeteria_until = None;
            actor.go_to(&self.world, desk);
            self.log(format!("{name} is heading back to their desk."));
        }

        if now >= self.next_cafeteria {
            self.schedule_cafeteria(now);
            self.next_cafeteria = now + CAFETERIA_INTERVAL;
        }
        if now >= self.next_coffee {
            self.schedule_coffee(now);
            self.next_coffee = now + COFFEE_INTERVAL;
        }
        if now >= self.next_roam {
            self.schedule_roam(now);
            self.next_roam = now + ROAM_INTERVAL;
        }
        if now >= self.next_chatter {
            self.schedule_chatter();
            self.next_chatter = now + CHATTER_INTERVAL;
        }

        if !self.cfg.no_auto
            && now >= self.next_auto
            && self.conversation.is_none()
            && self.chat.is_none()
            && self.actors.iter().all(|actor| !actor.busy)
        {
            self.schedule_auto(now);
        }
    }

    fn schedule_coffee(&mut self, now: Instant) {
        let candidate = self
            .actors
            .iter()
            .enumerate()
            .find(|(id, actor)| {
                (*id == MANAGER_ID || *id == SECRETARY_ID)
                    && !actor.busy
                    && actor.path.is_empty()
                    && actor.coffee_until.is_none()
                    && actor.state != ActorState::Drinking
            })
            .map(|(id, _)| id);
        let Some(id) = candidate else { return };
        let station = self
            .world
            .coffee_near(self.actors[id].pos)
            .unwrap_or(COFFEE_STATIONS[0]);
        let spot = self.meeting_spot(station);
        self.actors[id].go_to(&self.world, spot);
        self.actors[id].coffee_until = Some(now + COFFEE_INTERVAL / 2);
        self.log(format!(
            "{} is heading to the coffee station.",
            self.actors[id].name
        ));
    }

    fn schedule_cafeteria(&mut self, now: Instant) {
        let candidates: Vec<usize> = self
            .actors
            .iter()
            .enumerate()
            .filter(|(id, actor)| {
                !matches!(actor.role, "Office Manager")
                    && *id != SECRETARY_ID
                    && !actor.busy
                    && actor.path.is_empty()
                    && actor.cafeteria_until.is_none()
            })
            .map(|(id, _)| id)
            .collect();
        let Some(&id) = candidates.get(self.cafeteria_index % candidates.len().max(1)) else {
            return;
        };
        self.cafeteria_index = self.cafeteria_index.wrapping_add(7);
        let station = COFFEE_STATIONS[self.cafeteria_index % COFFEE_STATIONS.len()];
        let spot = self.meeting_spot(station);
        let name = self.actors[id].name;
        let actor = &mut self.actors[id];
        actor.go_to(&self.world, spot);
        actor.coffee_until = Some(now + CAFETERIA_VISIT);
        actor.cafeteria_until = Some(now + CAFETERIA_VISIT);
        self.log(format!("{name} is heading to the cafeteria."));
    }

    fn schedule_roam(&mut self, now: Instant) {
        let secretary = &mut self.actors[SECRETARY_ID];
        if secretary.busy || !secretary.path.is_empty() {
            return;
        }
        let targets = [
            (8, 9),
            (12, 13),
            (52, 10),
            (58, 12),
            (9, 21),
            (55, 21),
            (42, 8),
            (59, 3),
        ];
        let target = targets
            .into_iter()
            .cycle()
            .skip(self.auto_index % targets.len())
            .find(|pos| self.world.is_walkable(*pos))
            .unwrap_or((56, 3));
        secretary.go_to(&self.world, target);
        secretary.roam_until = Some(now + ROAM_INTERVAL);
        self.log("Malfoid is walking around supervising the office.".to_string());
    }

    fn schedule_chatter(&mut self) {
        let candidates: Vec<usize> = self
            .actors
            .iter()
            .enumerate()
            .filter(|(_, actor)| {
                !actor.busy && matches!(actor.state, ActorState::Working | ActorState::Idle)
            })
            .map(|(id, _)| id)
            .collect();
        let Some(&id) = candidates.get(self.chatter_index % candidates.len().max(1)) else {
            return;
        };
        self.chatter_index = self.chatter_index.wrapping_add(5);
        let text = CHATTER_LINES[self.chatter_index % CHATTER_LINES.len()];
        let name = self.actors[id].name;
        self.actors[id].set_bubble(text.to_string(), 6, false);
        self.log(format!("{name}: {text}"));
    }

    pub fn handle_event(&mut self, event: AgentEvent, now: Instant) {
        match event {
            AgentEvent::Reply {
                actor_id,
                kind,
                reply,
            } => {
                let text = reply.text.clone();
                if let Some(actor) = self.actors.get_mut(actor_id) {
                    if let Some(session_id) = reply.session_id {
                        actor.session_id = Some(session_id);
                    }
                    actor.set_bubble(text.clone(), 11, false);
                    actor.state = ActorState::Talking;
                }

                match kind {
                    AskKind::Task { task, .. } => {
                        if let Some(actor) = self.actors.get_mut(actor_id) {
                            actor.busy = false;
                            if let Some(pos) = actor.todo.iter().position(|item| item == &task) {
                                actor.todo.remove(pos);
                            }
                        }
                        let name = self.actors[actor_id].name;
                        self.log(format!(
                            "{name} finished in {}: {}",
                            self.cfg.workdir.display(),
                            short(&text, 110)
                        ));
                        self.start_next_queued(actor_id);
                    }
                    AskKind::AutoStart { from, to } => {
                        self.log(format!(
                            "{} -> {}: {}",
                            self.actors[from].name,
                            self.actors[to].name,
                            short(&text, 72)
                        ));
                        let mut message = format!("{} just said: {}", self.actors[from].name, text);
                        if let Some(extra) = self.take_user_messages() {
                            message.push_str(&format!(
                                "\n\nThe owner interjects in the meeting: {extra}"
                            ));
                        }
                        let req = self.request_for(
                            AskKind::AutoReply { from, to },
                            to,
                            message,
                            format!("office-auto:{}", self.actors[to].name),
                        );
                        self.actors[to].state = ActorState::Thinking;
                        spawn_ask(self.tx.clone(), self.cfg.clone(), req);
                        if let Some(active) = self.conversation.as_mut() {
                            active.stage = ConvStage::WaitingSecond;
                        }
                    }
                    AskKind::AutoReply { from, to } => {
                        self.log(format!(
                            "{} -> {}: {}",
                            self.actors[to].name,
                            self.actors[from].name,
                            short(&text, 72)
                        ));
                        if self.conversation.is_some() && !self.meeting_messages.is_empty() {
                            let mut message =
                                format!("{} just said: {}", self.actors[to].name, text);
                            if let Some(extra) = self.take_user_messages() {
                                message.push_str(&format!(
                                    "\n\nThe owner interjects in the meeting: {extra}"
                                ));
                            }
                            let req = self.request_for(
                                AskKind::AutoStart { from, to },
                                from,
                                message,
                                format!("office-auto:{}", self.actors[from].name),
                            );
                            self.actors[from].state = ActorState::Thinking;
                            spawn_ask(self.tx.clone(), self.cfg.clone(), req);
                            if let Some(active) = self.conversation.as_mut() {
                                active.stage = ConvStage::WaitingFirst;
                                active.done_at = None;
                            }
                        } else if let Some(active) = self.conversation.as_mut() {
                            active.stage = ConvStage::Cooldown;
                            active.done_at = Some(now + Duration::from_secs(2));
                        }
                    }
                }
            }
            AgentEvent::Error {
                actor_id,
                kind,
                error,
            } => {
                if let Some(actor) = self.actors.get_mut(actor_id) {
                    actor.busy = false;
                    actor.state = ActorState::Idle;
                    actor.set_bubble(format!("error: {}", short(&error, 80)), 6, true);
                }
                self.log(format!(
                    "! {} error: {}",
                    self.actors[actor_id].name,
                    short(&error, 90)
                ));
                if let AskKind::Task { task, .. } = &kind {
                    self.log(format!(
                        "{} could not finish: {}",
                        self.actors[actor_id].name,
                        short(task, 70)
                    ));
                }
                if matches!(&kind, AskKind::AutoStart { .. } | AskKind::AutoReply { .. }) {
                    self.finish_conversation(now);
                }
                if let AskKind::Task { actor_id, .. } = kind {
                    self.start_next_queued(actor_id);
                }
            }
        }
    }

    pub fn log(&mut self, message: String) {
        self.log.push_front(message);
        if self.log.len() > 80 {
            self.log.pop_back();
        }
        if self.log_scroll > 0 {
            self.log_scroll = (self.log_scroll + 1).min(self.log.len());
        }
    }

    pub fn handle_mouse(&mut self, event: MouseEvent) {
        match event.kind {
            MouseEventKind::ScrollUp => {
                self.log_scroll = (self.log_scroll + 3).min(self.log.len());
            }
            MouseEventKind::ScrollDown => {
                self.log_scroll = self.log_scroll.saturating_sub(3);
            }
            _ => {}
        }
    }

    fn handle_chat_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Enter {
            let chat = self.chat.take().expect("chat overlay is open");
            let message = chat.input.trim().to_string();
            if !message.is_empty() {
                if chat.broadcast {
                    self.send_broadcast(message);
                } else if chat.meeting {
                    self.send_meeting_message(message);
                } else {
                    self.send_user(chat.target, message);
                }
            }
            return;
        }

        if let Some(chat) = self.chat.as_mut() {
            match key.code {
                KeyCode::Esc => self.chat = None,
                KeyCode::Backspace => {
                    chat.input.pop();
                }
                KeyCode::Char(c) if !c.is_control() && chat.input.chars().count() < 240 => {
                    chat.input.push(c);
                }
                _ => {}
            }
        }
    }

    fn move_player(&mut self, dx: i16, dy: i16) {
        let next = (self.player.0 + dx, self.player.1 + dy);
        if !self.world.is_walkable(next) {
            return;
        }
        let previous_room = self.world.room_at(self.player);
        self.player = next;
        let room = self.world.room_at(self.player);
        if room != previous_room {
            let room = room.unwrap_or("somewhere else");
            self.log(format!("You entered the {room}."));
        }
    }

    pub fn task_target(&self) -> usize {
        SECRETARY_ID
    }

    fn open_chat(&mut self) {
        let room = self.world.room_at(self.player).unwrap_or("this area");
        self.chat = Some(Chat {
            target: SECRETARY_ID,
            input: String::new(),
            meeting: false,
            broadcast: true,
            room: Some(room),
        });
        self.log(
            "You called a meeting. Type a task for everyone and press Enter.".to_string(),
        );
        self.summon_attendees();
    }

    fn handle_meeting(&mut self) {
        if let Some(conv) = self.conversation {
            let target = if matches!(conv.stage, ConvStage::WaitingSecond | ConvStage::Cooldown) {
                conv.to
            } else {
                conv.from
            };
            self.chat = Some(Chat {
                target,
                input: String::new(),
                meeting: true,
                broadcast: false,
                room: None,
            });
            return;
        }

        self.call_meeting(Instant::now());
    }

    fn call_meeting(&mut self, now: Instant) {
        let Some(room) = self.world.room_at(self.player) else {
            self.log("Stand inside a room to meet its staff.".to_string());
            return;
        };
        let mut nearby: Vec<(usize, i32)> = self
            .actors
            .iter()
            .filter(|actor| {
                !actor.busy
                    && self.world.room_at(actor.pos) == Some(room)
                    && !self.conversation.is_some_and(|conv| {
                        conv.from == actor.id || conv.to == actor.id
                    })
            })
            .map(|actor| {
                let dx = i32::from((actor.pos.0 - self.player.0).abs());
                let dy = i32::from((actor.pos.1 - self.player.1).abs());
                (actor.id, dx + dy)
            })
            .collect();
        nearby.sort_by_key(|&(_, distance)| distance);

        if nearby.len() < 2 {
            self.log(format!(
                "You need two available people in the {room} to call a meeting."
            ));
            return;
        }

        let (from, _) = nearby[0];
        let (to, _) = nearby[1];
        self.start_conversation(now, from, to, "the owner's quick sync");
        self.log(format!(
            "You called a meeting in the {room}: {} and {} are talking about the owner's quick sync",
            self.actors[from].name, self.actors[to].name
        ));
    }

    fn summon_attendees(&mut self) {
        let mut taken: HashSet<Pos> = self.actors.iter().map(|actor| actor.pos).collect();
        let mut names = Vec::new();
        for id in 0..RANDOM_STAFF_START {
            let spot = self.free_meeting_spot(&taken);
            taken.insert(spot);
            let actor = &mut self.actors[id];
            actor.go_to(&self.world, spot);
            actor.set_bubble("To the meeting room".to_string(), 6, false);
            names.push(actor.name);
        }
        self.log(format!(
            "The owner called a meeting. Heading to the meeting room: {}",
            names.join(", ")
        ));
    }

    fn free_meeting_spot(&self, taken: &HashSet<Pos>) -> Pos {
        let mut best: Option<(i32, Pos)> = None;
        for y in 1..=4 {
            for x in 33..=54 {
                let pos = (x, y);
                if !self.world.is_walkable(pos) || taken.contains(&pos) {
                    continue;
                }
                let distance = (x - MEETING_TABLE.0).abs() as i32
                    + (y - MEETING_TABLE.1).abs() as i32;
                if best.is_none_or(|(current, _)| distance < current) {
                    best = Some((distance, pos));
                }
            }
        }
        best.map(|(_, pos)| pos).unwrap_or(MEETING_TABLE)
    }

    fn send_meeting_message(&mut self, message: String) {
        let (restart, from, to, topic) = {
            let Some(conv) = self.conversation.as_mut() else {
                self.log("The meeting ended before your message arrived.".to_string());
                return;
            };
            self.meeting_messages.push(message.clone());
            let restart = conv.stage == ConvStage::Cooldown;
            if restart {
                conv.stage = ConvStage::WaitingFirst;
                conv.done_at = None;
            }
            (restart, conv.from, conv.to, conv.topic)
        };

        if restart {
            let mut prompt = format!("Bring up {topic} with {}", self.actors[to].name);
            if let Some(extra) = self.take_user_messages() {
                prompt.push_str(&format!("\n\nThe owner interjects in the meeting: {extra}"));
            }
            let req = self.request_for(
                AskKind::AutoStart { from, to },
                from,
                prompt,
                format!("office-auto:{}", self.actors[from].name),
            );
            self.actors[from].busy = true;
            self.actors[from].state = ActorState::Thinking;
            spawn_ask(self.tx.clone(), self.cfg.clone(), req);
        }

        self.log(format!("You -> meeting: {}", short(&message, 72)));
    }

    fn take_user_messages(&mut self) -> Option<String> {
        let messages = std::mem::take(&mut self.meeting_messages);
        (!messages.is_empty()).then(|| messages.join("\n"))
    }

    fn needs_approval(message: &str) -> bool {
        let lower = message.to_ascii_lowercase();
        ["approval", "approve", "sign off", "permission"]
            .iter()
            .any(|phrase| lower.contains(phrase))
    }

    fn record_task(&mut self, id: usize, message: &str) -> bool {
        if Self::needs_approval(message) {
            self.actors[id].pending_approvals.push(message.to_string());
            true
        } else {
            self.actors[id].todo.push(message.to_string());
            false
        }
    }

    fn approve_pending_directly(&mut self) {
        let Some(id) = (0..RANDOM_STAFF_START)
            .find(|&id| !self.actors[id].pending_approvals.is_empty())
        else {
            self.log("No tasks are waiting for your approval.".to_string());
            return;
        };
        let name = self.actors[id].name;
        let task = self.actors[id].pending_approvals.remove(0);
        self.actors[id].todo.push(task.clone());
        self.actors[id].set_bubble("Approved".to_string(), 6, false);
        self.log(format!("You approved {}: {}", name, short(&task, 60)));
        self.start_task(id, task);
    }

    fn approve_pending_via_secretary(&mut self) {
        let Some(id) = (0..RANDOM_STAFF_START)
            .find(|&id| !self.actors[id].pending_approvals.is_empty())
        else {
            self.secretary_says("No tasks are waiting for your approval.".to_string());
            return;
        };
        let name = self.actors[id].name;
        let task = self.actors[id].pending_approvals.remove(0);
        self.actors[id].todo.push(task.clone());
        self.actors[id].set_bubble("Approved".to_string(), 6, false);
        self.secretary_says(format!(
            "Malfoid approved {} on your behalf: {}",
            name,
            short(&task, 56)
        ));
        self.start_task(id, task);
    }

    fn office_update(&self) -> String {
        let approvals: Vec<String> = self.actors[..RANDOM_STAFF_START]
            .iter()
            .flat_map(|actor| {
                actor
                    .pending_approvals
                    .iter()
                    .map(move |task| format!("{}: {}", actor.name, short(task, 28)))
            })
            .take(4)
            .collect();
        if !approvals.is_empty() {
            return format!("Pending approvals: {}", approvals.join("; "));
        }

        let pending: Vec<String> = self.actors[..RANDOM_STAFF_START]
            .iter()
            .filter(|actor| !actor.todo.is_empty())
            .take(6)
            .map(|actor| {
                format!(
                    "{}: {}",
                    actor.name,
                    short(actor.todo.last().expect("todo exists"), 28)
                )
            })
            .collect();
        if pending.is_empty() {
            "Everything is caught up in the office.".to_string()
        } else {
            format!("Here is the update: {}", pending.join("; "))
        }
    }

    fn request_secretary_update(&mut self) {
        let update = self.office_update();
        self.dismiss_attendees();
        self.secretary_says(update);
    }

    fn dismiss_attendees(&mut self) {
        for id in 0..RANDOM_STAFF_START {
            let desk = self.actors[id].desk;
            let actor = &mut self.actors[id];
            actor.go_to(&self.world, desk);
            actor.bubble = None;
        }
        self.log("The meeting is over. Everyone heads back to their office.".to_string());
    }

    fn send_broadcast(&mut self, message: String) {
        self.log(format!("You -> team: {}", short(&message, 72)));
        self.dismiss_attendees();
        let mut waiting = 0;
        for id in 0..RANDOM_STAFF_START {
            if self.record_task(id, &message) {
                waiting += 1;
            }
            let text = if self.actors[id].pending_approvals.contains(&message) {
                "Waiting for approval"
            } else {
                "Task received"
            };
            self.actors[id].set_bubble(text.to_string(), 8, false);
        }
        if waiting > 0 {
            self.log(format!(
                "{waiting} tasks need approval. Press Y or ask Malfoid to approve."
            ));
        } else {
            self.start_task(TEAM_TASK_EXECUTOR, message);
        }
    }

    fn send_user(&mut self, target: usize, message: String) {
        let name = self.actors[target].name;
        self.log(format!("You -> {}: {}", name, short(&message, 72)));
        let lower = message.to_ascii_lowercase();
        if target == SECRETARY_ID && lower.trim_start().starts_with("approve") {
            self.approve_pending_via_secretary();
            return;
        }
        if target == SECRETARY_ID && lower.contains("update") {
            self.request_secretary_update();
            return;
        }
        if Self::needs_approval(&message) {
            self.dismiss_attendees();
            self.record_task(target, &message);
            let name = self.actors[target].name;
            self.log(format!(
                "{name}'s task needs approval. Press Y or ask Malfoid to approve."
            ));
            self.actors[target].set_bubble("Waiting for approval".to_string(), 8, false);
            return;
        }

        self.actors[target].todo.push(message.clone());
        self.dismiss_attendees();
        self.start_task(target, message);
    }

    fn start_task(&mut self, id: usize, message: String) {
        let name = self.actors[id].name;
        if self.actors[id].busy {
            self.task_queue.push_back((id, message));
            self.log(format!("{name} is busy; the task is queued."));
            return;
        }
        let req = self.request_for(
            AskKind::Task {
                actor_id: id,
                task: message.clone(),
            },
            id,
            message.clone(),
            format!("office-task:{name}"),
        );
        {
            let actor = &mut self.actors[id];
            actor.busy = true;
            actor.state = ActorState::Thinking;
            actor.set_bubble("on it…".to_string(), 20, false);
        }
        spawn_ask(self.tx.clone(), self.cfg.clone(), req);
        self.log(format!(
            "{name} is working in {}: {}",
            self.cfg.workdir.display(),
            short(&message, 80)
        ));
    }

    fn start_next_queued(&mut self, id: usize) {
        let Some(pos) = self.task_queue.iter().position(|(owner, _)| *owner == id) else {
            return;
        };
        let (_, task) = self
            .task_queue
            .remove(pos)
            .expect("queued task position is valid");
        self.start_task(id, task);
    }

    fn request_for(
        &self,
        kind: AskKind,
        actor_id: usize,
        message: String,
        title: String,
    ) -> AskRequest {
        let actor = &self.actors[actor_id];
        AskRequest {
            kind,
            actor_id,
            name: actor.name,
            role: actor.role,
            agent: self
                .cfg
                .agent
                .clone()
                .unwrap_or_else(|| actor.opencode_agent.to_string()),
            session_id: actor.session_id.clone(),
            message,
            title,
            context: self.context(),
        }
    }

    fn context(&self) -> Vec<String> {
        self.log.iter().rev().take(4).cloned().collect()
    }

    fn schedule_auto(&mut self, now: Instant) {
        let &(from, to, topic) = &SCENARIOS[self.auto_index % SCENARIOS.len()];
        self.auto_index += 1;
        self.start_conversation(now, from, to, topic);
    }

    fn start_conversation(&mut self, now: Instant, from: usize, to: usize, topic: &'static str) {
        let room = self
            .world
            .room_at(self.actors[to].pos)
            .unwrap_or("the office");
        let spot = self.meeting_spot(self.actors[to].pos);
        self.actors[from].go_to(&self.world, spot);
        self.actors[from].stress = self.actors[from].stress.saturating_add(1).min(3);
        self.actors[to].stress = self.actors[to].stress.saturating_add(1).min(3);
        self.actors[to].busy = true;
        if self.actors[from].path.is_empty() {
            self.actors[from].state = ActorState::Thinking;
        }
        self.conversation = Some(Conversation {
            from,
            to,
            topic,
            stage: ConvStage::Walking,
            done_at: None,
        });
        self.meeting_messages.clear();
        self.next_auto = now + self.cfg.auto_interval;
        self.log(format!(
            "{} is walking to the {} to ask {} about {}",
            self.actors[from].name, room, self.actors[to].name, topic
        ));
    }

    fn meeting_spot(&self, target: Pos) -> Pos {
        let occupied: HashSet<Pos> = self.actors.iter().map(|actor| actor.pos).collect();
        self.world
            .neighbors(target)
            .into_iter()
            .find(|pos| !occupied.contains(pos))
            .unwrap_or(target)
    }

    fn secretary_says(&mut self, message: String) {
        self.actors[SECRETARY_ID].set_bubble(message.clone(), 9, false);
        self.log(format!("Secretary: {message}"));
    }

    fn open_secretary_chat(&mut self) {
        let room = self.world.room_at(self.player).unwrap_or("this area");
        self.chat = Some(Chat {
            target: SECRETARY_ID,
            input: String::new(),
            meeting: false,
            broadcast: false,
            room: Some(room),
        });
        self.log(
            "Direct message to Malfoid. Type your message and press Enter.".to_string(),
        );
    }

    fn begin_report(&mut self) {
        let Some(conv) = self.conversation else {
            return;
        };
        self.meeting_messages.clear();
        self.actors[conv.from].busy = false;
        self.actors[conv.to].busy = false;
        self.actors[conv.to].stress = 0;
        let listener_desk = self.actors[conv.to].desk;
        self.actors[conv.to].go_to(&self.world, listener_desk);
        let spot = self.meeting_spot(self.actors[SECRETARY_ID].pos);
        self.actors[conv.from].go_to(&self.world, spot);
        if let Some(active) = self.conversation.as_mut() {
            active.stage = ConvStage::Reporting;
            active.done_at = None;
        }
        self.log(format!(
            "{} is coming to tell Malfoid {} is finished",
            self.actors[conv.from].name, conv.topic
        ));
    }

    fn complete_report(&mut self, now: Instant) {
        let Some(conv) = self.conversation.take() else {
            return;
        };
        let reporter = conv.from;
        self.actors[reporter].stress = 0;
        self.actors[reporter].set_bubble("Done — Malfoid will tell you.".to_string(), 3, false);
        let reporter_desk = self.actors[reporter].desk;
        self.actors[reporter].go_to(&self.world, reporter_desk);
        let name = self.actors[reporter].name;
        self.secretary_says(format!("{name} says {} is finished", conv.topic));
        self.next_auto = now + self.cfg.auto_interval;
    }

    fn finish_conversation(&mut self, now: Instant) {
        let Some(conv) = self.conversation.take() else {
            return;
        };
        self.meeting_messages.clear();
        let desks = [self.actors[conv.from].desk, self.actors[conv.to].desk];
        for (actor_id, desk) in [(conv.from, desks[0]), (conv.to, desks[1])] {
            self.actors[actor_id].busy = false;
            self.actors[actor_id].go_to(&self.world, desk);
        }
        self.next_auto = now + self.cfg.auto_interval;
        self.log("The meeting wrapped up. Everyone heads back to their desks.".to_string());
    }
}

fn short(text: &str, limit: usize) -> String {
    let one_line = text.replace('\n', " ").trim().to_string();
    if one_line.chars().count() <= limit {
        return one_line;
    }
    let prefix: String = one_line.chars().take(limit.saturating_sub(3)).collect();
    format!("{prefix}...")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opencode::Reply;

    #[test]
    fn staff_covers_the_full_company_with_walkable_desks() {
        let staff = Actor::office_staff();
        let world = World::new();
        assert_eq!(staff.len(), 30);
        for name in [
            "Pixel", "Forge", "Relay", "Atlas", "North", "Prism", "Cipher", "Tally", "Probe",
            "Malfoid", "Harmony", "Manager", "Ghost", "Vault", "Scribe", "Echo", "Stack", "Muse",
            "Signal", "Lex", "Nova", "Orbit", "Barista", "Greeter", "Sentry",
        ] {
            assert!(
                staff.iter().any(|actor| actor.name == name),
                "missing staff member {name}"
            );
        }
        let desks: HashSet<_> = staff.iter().map(|actor| actor.desk).collect();
        assert_eq!(desks.len(), staff.len());
        assert!(staff.iter().all(|actor| world.is_walkable(actor.desk)));
    }

    #[test]
    fn i_toggles_the_info_overlay() {
        let (mut app, _rx) = App::new(Config::default());
        assert!(!app.info);
        app.handle_key(KeyEvent::from(KeyCode::Char('i')));
        assert!(app.info);
        app.handle_key(KeyEvent::from(KeyCode::Char('I')));
        assert!(!app.info);
    }

    #[test]
    fn p_toggles_the_todo_overlay() {
        let (mut app, _rx) = App::new(Config::default());
        assert!(!app.todos);
        app.handle_key(KeyEvent::from(KeyCode::Char('p')));
        assert!(app.todos);
        assert!(!app.info);
        app.handle_key(KeyEvent::from(KeyCode::Char('P')));
        assert!(!app.todos);
    }

    #[tokio::test]
    async fn assigned_tasks_are_added_to_todo_lists() {
        let (mut app, _rx) = App::new(Config::default());
        let before = app.actors[0].todo.len();
        app.send_user(0, "draft the brief".to_string());
        assert_eq!(app.actors[0].todo.len(), before + 1);
        assert!(app.actors[0].todo.iter().any(|task| task == "draft the brief"));
    }

    #[tokio::test]
    async fn team_task_is_executed_by_one_agent_in_the_project_folder() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_broadcast("add license.md".to_string());

        assert!(app.actors[TEAM_TASK_EXECUTOR].busy);
        assert!(app.log.iter().any(|line| {
            line.contains("Byte is working in") && line.contains("add license.md")
        }));
        assert_eq!(
            app.actors[TEAM_TASK_EXECUTOR]
                .todo
                .iter()
                .filter(|task| task.as_str() == "add license.md")
                .count(),
            1
        );
    }

    #[test]
    fn task_reply_clears_the_todo_and_reports_the_work() {
        let (mut app, _rx) = App::new(Config::default());
        app.actors[1].todo.push("add license.md".to_string());
        app.handle_event(
            AgentEvent::Reply {
                actor_id: 1,
                kind: AskKind::Task {
                    actor_id: 1,
                    task: "add license.md".to_string(),
                },
                reply: Reply {
                    text: "Added LICENSE.md".to_string(),
                    session_id: None,
                },
            },
            Instant::now(),
        );

        assert!(!app.actors[1].busy);
        assert!(!app.actors[1].todo.contains(&"add license.md".to_string()));
        assert!(app.log.iter().any(|line| {
            line.contains("Byte finished in") && line.contains("Added LICENSE.md")
        }));
    }

    #[tokio::test]
    async fn tasks_for_a_busy_agent_run_after_it_finishes() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_user(0, "first task".to_string());
        app.send_user(0, "second task".to_string());

        assert!(app.actors[0].busy);
        assert!(app
            .task_queue
            .iter()
            .any(|(id, task)| *id == 0 && task == "second task"));

        app.handle_event(
            AgentEvent::Reply {
                actor_id: 0,
                kind: AskKind::Task {
                    actor_id: 0,
                    task: "first task".to_string(),
                },
                reply: Reply {
                    text: "First task done".to_string(),
                    session_id: None,
                },
            },
            Instant::now(),
        );

        assert!(app.task_queue.is_empty());
        assert!(!app.actors[0].todo.contains(&"first task".to_string()));
        assert!(app.actors[0].todo.contains(&"second task".to_string()));
        assert!(app.actors[0].busy);
    }

    #[test]
    fn startup_log_announces_the_project_folder() {
        let cfg = Config::default();
        let expected = cfg.workdir.display().to_string();
        let (app, _rx) = App::new(cfg);
        assert!(app.log.iter().any(|line| line == &format!("Working folder: {expected}")));
    }

    #[test]
    fn idle_actors_show_random_chatter_bubbles() {
        let (mut app, _rx) = App::new(Config::default());
        app.schedule_chatter();
        let chatter: Vec<&str> = app
            .actors
            .iter()
            .filter_map(|actor| actor.bubble.as_ref().map(|bubble| bubble.text.as_str()))
            .filter(|text| CHATTER_LINES.contains(text))
            .collect();
        assert_eq!(chatter.len(), 1, "expected one idle chatter bubble");
        assert!(
            app.log
                .iter()
                .any(|line| CHATTER_LINES.iter().any(|text| line.ends_with(*text)))
        );
    }

    #[test]
    fn approval_tasks_wait_before_entering_todos() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_broadcast("needs approval: publish the docs".to_string());
        for id in 0..RANDOM_STAFF_START {
            assert!(
                app.actors[id]
                    .pending_approvals
                    .contains(&"needs approval: publish the docs".to_string()),
                "{} is missing the approval task",
                app.actors[id].name
            );
            assert!(!app.actors[id].todo.contains(&"needs approval: publish the docs".to_string()));
        }
        assert!(app.log.iter().any(|line| line.contains("tasks need approval")));
    }

    #[tokio::test]
    async fn y_approves_a_waiting_task_directly() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_broadcast("approval: publish the docs".to_string());
        app.handle_key(KeyEvent::from(KeyCode::Char('y')));

        assert!(app.actors[0].pending_approvals.is_empty());
        assert!(app.actors[0].todo.contains(&"approval: publish the docs".to_string()));
        assert!(app.log.iter().any(|line| line.contains("You approved Ada")));
    }

    #[tokio::test]
    async fn secretary_can_approve_a_waiting_task_via_direct_message() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_broadcast("approval: publish the docs".to_string());
        app.handle_key(KeyEvent::from(KeyCode::Char(' ')));
        app.chat.as_mut().expect("chat is open").input = "approve it".to_string();
        app.handle_chat_key(KeyEvent::from(KeyCode::Enter));

        assert!(app.actors[0].pending_approvals.is_empty());
        assert!(app.actors[0].todo.contains(&"approval: publish the docs".to_string()));
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Malfoid approved Ada"))
        );
    }

    #[test]
    fn secretary_reports_pending_approvals() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_broadcast("approval: publish the docs".to_string());
        app.handle_key(KeyEvent::from(KeyCode::Char('u')));
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Pending approvals:"))
        );
    }

    #[test]
    fn u_asks_the_secretary_for_progress() {
        let (mut app, _rx) = App::new(Config::default());
        app.handle_key(KeyEvent::from(KeyCode::Char('u')));
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Here is the update:"))
        );
        assert!(
            app.actors[SECRETARY_ID]
                .bubble
                .as_ref()
                .is_some_and(|bubble| bubble.text.contains("Here is the update"))
        );
    }

    #[test]
    fn secretary_reports_an_update_when_asked() {
        let (mut app, _rx) = App::new(Config::default());
        app.send_user(SECRETARY_ID, "give me the update".to_string());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Here is the update:"))
        );
        assert!(app.log.iter().any(|line| line.contains("heads back to their office")));
    }

    #[tokio::test]
    async fn entering_a_message_sends_everyone_back_to_their_offices() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (9, 20);
        app.handle_key(KeyEvent::from(KeyCode::Char('t')));
        app.chat.as_mut().expect("chat is open").input = "send the update".to_string();
        app.handle_chat_key(KeyEvent::from(KeyCode::Enter));

        for id in 0..RANDOM_STAFF_START {
            let destination = *app.actors[id].path.back().unwrap_or(&app.actors[id].pos);
            assert_eq!(destination, app.actors[id].desk, "{} did not return", app.actors[id].name);
        }
    }

    #[test]
    fn pressing_t_summons_all_core_staff_except_random_late_staff() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (9, 20);
        app.handle_key(KeyEvent::from(KeyCode::Char('t')));

        let mut destinations = HashSet::new();
        for id in 0..RANDOM_STAFF_START {
            assert!(
                app.actors[id].state == ActorState::Walking || app.actors[id].pos.0 >= 33,
                "{} did not head to the meeting room",
                app.actors[id].name
            );
            let destination = *app.actors[id]
                .path
                .back()
                .unwrap_or(&app.actors[id].pos);
            assert_eq!(app.world.room_at(destination), Some("meeting room"));
            destinations.insert(destination);
        }
        assert_eq!(destinations.len(), RANDOM_STAFF_START);
        for id in RANDOM_STAFF_START..app.actors.len() {
            assert!(
                app.actors[id].path.is_empty(),
                "{} is random staff and should stay put",
                app.actors[id].name
            );
        }
        assert!(app.log.iter().any(|line| line.contains("owner called a meeting")));
    }

    #[test]
    fn mouse_wheel_scrolls_the_activity_log() {
        let (mut app, _rx) = App::new(Config::default());
        for index in 0..10 {
            app.log.push_front(format!("message {index}"));
        }
        let scroll = |kind| MouseEvent {
            kind,
            column: 0,
            row: 0,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };

        app.handle_mouse(scroll(MouseEventKind::ScrollUp));
        assert_eq!(app.log_scroll, 3);
        app.handle_mouse(scroll(MouseEventKind::ScrollDown));
        assert_eq!(app.log_scroll, 0);

        app.log_scroll = 2;
        app.log("new activity".to_string());
        assert_eq!(app.log_scroll, 3);
    }

    #[test]
    fn walking_into_a_new_office_is_logged() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (20, 8);
        app.handle_key(KeyEvent::from(KeyCode::Char('a')));
        app.handle_key(KeyEvent::from(KeyCode::Char('a')));
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You entered the engineering"))
        );
    }

    #[test]
    fn t_calls_the_team_and_opens_a_broadcast_chat() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (56, 9);
        app.open_chat();
        let chat = app.chat.as_ref().expect("chat is open");
        assert_eq!(chat.target, SECRETARY_ID);
        assert!(chat.broadcast);
        assert_eq!(chat.room, Some("QA test"));
        for id in [0, 1, MANAGER_ID, SECRETARY_ID] {
            assert!(!app.actors[id].path.is_empty(), "{} stayed put", app.actors[id].name);
        }
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You called a meeting. Type a task"))
        );
    }

    #[tokio::test]
    async fn t_task_is_given_to_every_core_actor() {
        let (mut app, _rx) = App::new(Config::default());
        app.handle_key(KeyEvent::from(KeyCode::Char('t')));
        app.chat.as_mut().expect("chat is open").input = "ship the release".to_string();
        app.handle_chat_key(KeyEvent::from(KeyCode::Enter));

        for id in 0..RANDOM_STAFF_START {
            assert!(
                app.actors[id].todo.iter().any(|task| task == "ship the release"),
                "{} did not get the task",
                app.actors[id].name
            );
            assert_eq!(app.actors[id].desk, *app.actors[id].path.back().unwrap_or(&app.actors[id].pos));
        }
        for id in RANDOM_STAFF_START..app.actors.len() {
            assert!(app.actors[id].todo.len() == 1);
        }
        assert!(app.log.iter().any(|line| line.contains("You -> team: ship the release")));
    }

    #[test]
    fn cooldown_returns_agents_to_their_desks() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.schedule_auto(Instant::now());
        let conv = app.conversation.expect("conversation was scheduled");
        app.actors[conv.from].busy = true;
        if let Some(active) = app.conversation.as_mut() {
            active.stage = ConvStage::Cooldown;
            active.done_at = Some(Instant::now() - Duration::from_secs(1));
        }

        app.tick(Instant::now());

        assert!(
            app.conversation
                .is_some_and(|active| active.stage == ConvStage::Reporting)
        );
        assert!(!app.actors[conv.from].busy);
        assert!(!app.actors[conv.to].busy);
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("is coming to tell Malfoid"))
        );

        app.actors[conv.from].pos = app.actors[SECRETARY_ID].pos;
        app.tick(Instant::now());

        assert!(app.conversation.is_none());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Manager says the sprint backlog is finished"))
        );
    }

    #[tokio::test]
    async fn requester_reaches_the_listener_room_before_asking() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.schedule_auto(Instant::now());
        let conv = app.conversation.expect("conversation was scheduled");
        assert_eq!(conv.stage, ConvStage::Walking);
        assert_eq!(conv.from, MANAGER_ID);
        assert_eq!(
            app.world.room_at(app.actors[conv.from].pos),
            Some("hallway")
        );
        assert_eq!(
            app.world.room_at(app.actors[conv.to].pos),
            Some("engineering")
        );
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("is walking to the engineering to ask Byte"))
        );

        app.actors[conv.from].pos = app.actors[conv.to].pos;
        app.actors[conv.from].path.clear();
        app.tick(Instant::now());

        assert_eq!(
            app.conversation.map(|active| active.stage),
            Some(ConvStage::WaitingFirst)
        );
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("reached Byte in engineering and started talking"))
        );
    }

    #[test]
    fn owner_starts_in_the_owner_office_with_a_secretary() {
        let (app, _rx) = App::new(Config::default());
        assert_eq!(app.world.room_at(app.player), Some("owner office"));
        assert_eq!(app.actors[SECRETARY_ID].name, "Malfoid");
        assert_eq!(app.actors[SECRETARY_ID].role, "Secretary");
        assert_eq!(
            app.world.room_at(app.actors[SECRETARY_ID].pos),
            Some("owner office")
        );
    }

    #[tokio::test]
    async fn owner_assigns_tasks_to_the_secretary_with_t() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (9, 20);
        app.open_chat();
        assert_eq!(app.chat.as_ref().map(|chat| chat.target), Some(SECRETARY_ID));
        app.send_user(SECRETARY_ID, "draft the brief".to_string());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You -> Malfoid: draft the brief"))
        );
    }

    #[test]
    fn e_joins_an_active_meeting_and_queues_the_message() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.schedule_auto(Instant::now());
        app.handle_key(KeyEvent::from(KeyCode::Char('e')));

        let expected_target = app.conversation.unwrap().from;
        let chat = app.chat.as_ref().expect("meeting chat opened");
        assert!(chat.meeting);
        assert_eq!(chat.target, expected_target);

        app.handle_key(KeyEvent::from(KeyCode::Char('h')));
        app.handle_key(KeyEvent::from(KeyCode::Enter));

        assert_eq!(app.meeting_messages, vec!["h".to_string()]);
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You -> meeting: h"))
        );
        assert!(app.conversation.is_some());
    }

    #[tokio::test]
    async fn meeting_message_is_delivered_to_the_next_speaker() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.schedule_auto(Instant::now());
        let (from, to) = {
            let conv = app.conversation.expect("meeting was scheduled");
            (conv.from, conv.to)
        };
        if let Some(active) = app.conversation.as_mut() {
            active.stage = ConvStage::WaitingFirst;
        }
        app.actors[from].busy = true;
        app.send_meeting_message("ship it".to_string());

        app.handle_event(
            AgentEvent::Reply {
                actor_id: from,
                kind: AskKind::AutoStart { from, to },
                reply: Reply {
                    text: "let us review".to_string(),
                    session_id: None,
                },
            },
            Instant::now(),
        );

        assert!(app.meeting_messages.is_empty());
        assert_eq!(app.actors[to].state, ActorState::Thinking);
        assert!(
            app.conversation
                .is_some_and(|conv| conv.stage == ConvStage::WaitingSecond)
        );
    }

    #[test]
    fn e_calls_a_meeting_with_two_nearby_agents() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.player = (7, 10);
        app.actors[0].pos = (7, 9);
        app.actors[1].pos = (9, 10);

        app.handle_key(KeyEvent::from(KeyCode::Char('E')));

        let conv = app.conversation.expect("meeting was called");
        assert_eq!(HashSet::from([conv.from, conv.to]), HashSet::from([0, 1]));
        assert!(app.actors[conv.to].busy);
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You called a meeting"))
        );
    }

    #[test]
    fn e_without_two_nearby_agents_does_not_start_a_meeting() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.player = (22, 7);

        app.handle_key(KeyEvent::from(KeyCode::Char('e')));

        assert!(app.conversation.is_none());
        assert!(app.chat.is_none());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You need two available people"))
        );
    }

    #[test]
    fn scheduling_a_meeting_starts_the_walk_and_reserves_the_listener() {
        let cfg = Config {
            no_auto: true,
            ..Config::default()
        };
        let (mut app, _rx) = App::new(cfg);
        app.schedule_auto(Instant::now());

        let conv = app.conversation.expect("conversation was scheduled");
        assert!(!app.actors[conv.from].busy);
        assert!(!app.actors[conv.from].path.is_empty());
        assert!(app.actors[conv.to].busy);
        assert!(app.log.iter().any(|line| line.contains("walking to")));
    }

    #[test]
    fn space_opens_a_direct_message_to_the_secretary() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (10, 3);
        app.handle_key(KeyEvent::from(KeyCode::Char(' ')));
        let chat = app.chat.as_ref().expect("chat is open");
        assert_eq!(chat.target, SECRETARY_ID);
        assert!(!chat.meeting);
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Direct message to Malfoid"))
        );
    }

    #[tokio::test]
    async fn space_message_reaches_the_secretary() {
        let (mut app, _rx) = App::new(Config::default());
        app.handle_key(KeyEvent::from(KeyCode::Char(' ')));
        app.chat.as_mut().expect("chat is open").input = "check the meeting room".to_string();
        app.handle_chat_key(KeyEvent::from(KeyCode::Enter));
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You -> Malfoid: check the meeting room"))
        );
    }

    #[test]
    fn coffee_break_starts_near_a_station() {
        let (mut app, _rx) = App::new(Config::default());
        let now = Instant::now();
        app.actors[MANAGER_ID].pos = (45, 20);
        app.actors[MANAGER_ID].coffee_until = Some(now + Duration::from_secs(20));
        app.tick(now);
        assert_eq!(app.actors[MANAGER_ID].state, ActorState::Drinking);
        assert!(
            app.actors[MANAGER_ID]
                .bubble
                .as_ref()
                .is_some_and(|b| b.text.contains("Coffee"))
        );
    }

    #[test]
    fn secretary_supervises_by_walking_around() {
        let (mut app, _rx) = App::new(Config::default());
        let now = Instant::now();
        app.schedule_roam(now);
        assert!(!app.actors[SECRETARY_ID].path.is_empty());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("supervising"))
        );
    }

    #[test]
    fn office_manager_initiates_every_scheduled_conversation() {
        let (mut app, _rx) = App::new(Config::default());
        for _ in 0..SCENARIOS.len() {
            app.schedule_auto(Instant::now());
            let conv = app.conversation.expect("conversation was scheduled");
            assert_eq!(conv.from, MANAGER_ID);
            assert_ne!(conv.to, MANAGER_ID);
            app.finish_conversation(Instant::now());
        }
    }

    #[test]
    fn staff_take_turns_visiting_the_cafeteria() {
        let (mut app, _rx) = App::new(Config::default());
        let now = Instant::now();
        app.schedule_cafeteria(now);
        let travelers: Vec<usize> = app
            .actors
            .iter()
            .enumerate()
            .filter(|(_, actor)| actor.cafeteria_until.is_some())
            .map(|(id, _)| id)
            .collect();
        assert_eq!(travelers.len(), 1);
        let id = travelers[0];
        assert_ne!(id, MANAGER_ID);
        assert_ne!(id, SECRETARY_ID);
        assert!(!app.actors[id].path.is_empty());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("is heading to the cafeteria"))
        );

        app.actors[id].pos = COFFEE_STATIONS[0];
        app.actors[id].path.clear();
        let later = now + CAFETERIA_VISIT + Duration::from_secs(1);
        app.tick(later);
        assert!(app.actors[id].cafeteria_until.is_none());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("is heading back to their desk"))
        );
    }

    #[test]
    fn e_only_meets_people_in_the_current_room() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (59, 2);
        app.actors[1].pos = (59, 4);
        app.actors[2].pos = (60, 3);
        app.handle_key(KeyEvent::from(KeyCode::Char('e')));

        let conv = app.conversation.expect("meeting started");
        for id in [conv.from, conv.to] {
            assert_eq!(app.world.room_at(app.actors[id].pos), Some("owner office"));
        }
        assert!(app.actors[0].path.is_empty());
        assert_eq!(app.world.room_at(app.actors[0].pos), Some("research lab"));
        assert!(app.log.iter().any(|line| line.contains("meeting in the owner office")));
    }

    #[test]
    fn meeting_room_starts_empty_with_only_furniture() {
        let (app, _rx) = App::new(Config::default());
        let occupants: Vec<&Actor> = app
            .actors
            .iter()
            .filter(|actor| app.world.room_at(actor.pos) == Some("meeting room"))
            .collect();
        assert!(occupants.is_empty(), "meeting room has staff at startup");
        assert_eq!(app.world.symbol_at(MEETING_TABLE).0, '▤');
    }

    #[test]
    fn manager_has_a_desk_in_the_hallway() {
        let (app, _rx) = App::new(Config::default());
        assert_eq!(app.actors[MANAGER_ID].role, "Office Manager");
        assert_eq!(app.world.room_at(app.actors[MANAGER_ID].desk), Some("hallway"));
    }
}
