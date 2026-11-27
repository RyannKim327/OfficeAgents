use crate::{
    actors::{Actor, ActorState},
    config::Config,
    opencode::{AgentEvent, AskKind, AskRequest, spawn_ask},
    world::{Pos, World},
};
use crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

const SECRETARY_ID: usize = 14;

const SCENARIOS: &[(usize, usize, &str)] = &[
    (0, 1, "the onboarding spec"),
    (1, 4, "the failing integration test"),
    (4, 2, "the cramped settings layout"),
    (2, 3, "the release notes"),
    (3, 0, "the interview notes"),
    (6, 7, "the flaky build pipeline"),
    (8, 9, "the sprint roadmap"),
    (10, 11, "the data retention policy"),
    (12, 13, "the regression suite"),
    (7, 15, "the new hire checklist"),
    (5, 2, "the onboarding screens"),
    (7, 11, "the deployment rollback"),
    (1, 6, "the API contract"),
    (3, 9, "the changelog wording"),
];

pub struct Chat {
    pub target: usize,
    pub input: String,
    pub meeting: bool,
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
    pub should_quit: bool,
    pub next_auto: Instant,
    pub conversation: Option<Conversation>,
    meeting_messages: Vec<String>,
    tx: mpsc::UnboundedSender<AgentEvent>,
    auto_index: usize,
}

impl App {
    pub fn new(cfg: Config) -> (Self, mpsc::UnboundedReceiver<AgentEvent>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut log = VecDeque::new();
        log.push_front(
            "Welcome, owner. WASD moves, T gives staff in this office a task, E calls or joins a meeting, I shows staff info."
                .to_string(),
        );
        log.push_front("Agents use your existing opencode credentials.".to_string());
        log.push_front("Mabel, your secretary, brings you updates from the staff.".to_string());

        (
            Self {
                cfg,
                world: World::new(),
                actors: Actor::office_staff(),
                player: (50, 3),
                log,
                log_scroll: 0,
                chat: None,
                help: false,
                info: false,
                should_quit: false,
                next_auto: Instant::now() + Duration::from_secs(10),
                conversation: None,
                meeting_messages: Vec::new(),
                tx,
                auto_index: 0,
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
            KeyCode::Char('i') | KeyCode::Char('I') => self.info = !self.info,
            KeyCode::Esc => {}
            KeyCode::Char('w') | KeyCode::Up => self.move_player(0, -1),
            KeyCode::Char('a') | KeyCode::Left => self.move_player(-1, 0),
            KeyCode::Char('s') | KeyCode::Down => self.move_player(0, 1),
            KeyCode::Char('d') | KeyCode::Right => self.move_player(1, 0),
            KeyCode::Char('t') | KeyCode::Char('T') => self.open_chat(),
            KeyCode::Char('e') | KeyCode::Char('E') => self.handle_meeting(),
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

        if !self.cfg.no_auto
            && now >= self.next_auto
            && self.conversation.is_none()
            && self.chat.is_none()
            && self.actors.iter().all(|actor| !actor.busy)
        {
            self.schedule_auto(now);
        }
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
                    AskKind::User(_) => {
                        if let Some(actor) = self.actors.get_mut(actor_id) {
                            actor.busy = false;
                        }
                        let name = self.actors[actor_id].name;
                        self.secretary_says(format!("{name} says: {}", short(&text, 64)));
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
                if matches!(kind, AskKind::AutoStart { .. } | AskKind::AutoReply { .. }) {
                    self.finish_conversation(now);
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
                if chat.meeting {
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

    pub fn talk_target(&self) -> Option<usize> {
        let room = self.world.room_at(self.player)?;
        let mut best: Option<(usize, i32)> = None;
        for actor in &self.actors {
            let reserved = self
                .conversation
                .is_some_and(|conv| conv.from == actor.id || conv.to == actor.id);
            if actor.busy || reserved || self.world.room_at(actor.pos) != Some(room) {
                continue;
            }
            let dx = i32::from((actor.pos.0 - self.player.0).abs());
            let dy = i32::from((actor.pos.1 - self.player.1).abs());
            let distance = dx + dy;
            if best.is_none_or(|(_, current)| distance < current) {
                best = Some((actor.id, distance));
            }
        }
        best.map(|(id, _)| id)
    }

    fn open_chat(&mut self) {
        match self.talk_target() {
            Some(target) => {
                let room = self.world.room_at(self.player);
                self.chat = Some(Chat {
                    target,
                    input: String::new(),
                    meeting: false,
                    room,
                });
            }
            None => {
                let room = self.world.room_at(self.player).unwrap_or("this area");
                self.log(format!(
                    "No available staff in the {room}. Walk into their office and press T."
                ));
            }
        }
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
                room: None,
            });
            return;
        }

        self.call_meeting(Instant::now());
    }

    fn call_meeting(&mut self, now: Instant) {
        let mut nearby: Vec<(usize, i32)> = self
            .actors
            .iter()
            .filter(|actor| !actor.busy)
            .map(|actor| {
                let dx = i32::from((actor.pos.0 - self.player.0).abs());
                let dy = i32::from((actor.pos.1 - self.player.1).abs());
                (actor.id, dx + dy)
            })
            .filter(|(_, distance)| *distance <= 6)
            .collect();
        nearby.sort_by_key(|&(_, distance)| distance);

        if nearby.len() < 2 {
            self.log(
                "Stand within six tiles of two available agents to call a meeting.".to_string(),
            );
            return;
        }

        let (from, _) = nearby[0];
        let (to, _) = nearby[1];
        self.start_conversation(now, from, to, "the owner's quick sync");
        self.log(format!(
            "You called a meeting: {} and {} are talking about the owner's quick sync",
            self.actors[from].name, self.actors[to].name
        ));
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

    fn send_user(&mut self, target: usize, message: String) {
        let instruction = format!(
            "The owner asks you to: {message}\nAcknowledge briefly and say what you will do next."
        );
        let req = self.request_for(
            AskKind::User(target),
            target,
            instruction,
            format!("office-chat:{}", self.actors[target].name),
        );
        let name = self.actors[target].name;
        {
            let actor = &mut self.actors[target];
            actor.busy = true;
            actor.state = ActorState::Thinking;
            actor.set_bubble("thinking…".to_string(), 20, false);
        }
        spawn_ask(self.tx.clone(), self.cfg.clone(), req);
        self.log(format!("You -> {}: {}", name, short(&message, 72)));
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
            "{} is coming to tell Mabel {} is finished",
            self.actors[conv.from].name, conv.topic
        ));
    }

    fn complete_report(&mut self, now: Instant) {
        let Some(conv) = self.conversation.take() else {
            return;
        };
        let reporter = conv.from;
        self.actors[reporter].stress = 0;
        self.actors[reporter].set_bubble("Done — Mabel will tell you.".to_string(), 3, false);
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
        assert_eq!(staff.len(), 16);
        for name in [
            "Pixel", "Forge", "Relay", "Atlas", "North", "Prism", "Cipher", "Tally", "Probe",
            "Mabel", "Harmony",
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
                .any(|line| line.contains("You entered the UI/UX studio"))
        );
    }

    #[test]
    fn t_targets_staff_in_the_current_office() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (32, 7);
        app.open_chat();
        assert!(app.chat.is_none());
        assert!(app.log.iter().any(|line| line.contains("hallway")));

        app.player = (55, 9);
        app.open_chat();
        assert_eq!(app.chat.as_ref().map(|chat| chat.target), Some(3));
        assert_eq!(
            app.chat.as_ref().and_then(|chat| chat.room),
            Some("documentation")
        );

        app.chat = None;
        app.player = (25, 12);
        app.open_chat();
        assert_eq!(app.chat.as_ref().map(|chat| chat.target), Some(8));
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
                .any(|line| line.contains("is coming to tell Mabel"))
        );

        app.actors[conv.from].pos = app.actors[SECRETARY_ID].pos;
        app.tick(Instant::now());

        assert!(app.conversation.is_none());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Secretary: Ada says the onboarding spec is finished"))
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
        assert_eq!(
            app.world.room_at(app.actors[conv.from].pos),
            Some("research lab")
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
        assert_eq!(app.actors[SECRETARY_ID].name, "Mabel");
        assert_eq!(app.actors[SECRETARY_ID].role, "Secretary");
        assert_eq!(
            app.world.room_at(app.actors[SECRETARY_ID].pos),
            Some("owner office")
        );
    }

    #[tokio::test]
    async fn owner_can_still_assign_tasks_directly() {
        let (mut app, _rx) = App::new(Config::default());
        app.player = (8, 4);
        app.open_chat();
        assert_eq!(app.chat.as_ref().map(|chat| chat.target), Some(0));
        app.send_user(0, "draft the brief".to_string());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("You -> Ada: draft the brief"))
        );
    }

    #[test]
    fn secretary_relays_agent_replies_to_the_owner() {
        let (mut app, _rx) = App::new(Config::default());
        app.handle_event(
            AgentEvent::Reply {
                actor_id: 0,
                kind: AskKind::User(0),
                reply: Reply {
                    text: "Research notes are ready".to_string(),
                    session_id: None,
                },
            },
            Instant::now(),
        );

        assert!(
            app.log
                .iter()
                .any(|line| line == "Secretary: Ada says: Research notes are ready")
        );
        assert_eq!(
            app.actors[SECRETARY_ID]
                .bubble
                .as_ref()
                .map(|b| b.text.as_str()),
            Some("Ada says: Research notes are ready")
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
        app.player = (32, 7);

        app.handle_key(KeyEvent::from(KeyCode::Char('e')));

        assert!(app.conversation.is_none());
        assert!(app.chat.is_none());
        assert!(
            app.log
                .iter()
                .any(|line| line.contains("Stand within six tiles"))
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
}
