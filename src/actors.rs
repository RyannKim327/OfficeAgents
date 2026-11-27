use crate::world::{Pos, World};
use ratatui::style::Color;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const MOVE_DELAY: u8 = 2;
const HUMAN_GLYPHS: [char; 6] = ['👩', '👨', '🧑', '👱', '👦', '👧'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorState {
    Idle,
    Working,
    Walking,
    Talking,
    Thinking,
    Drinking,
}

#[derive(Clone, Debug)]
pub struct Bubble {
    pub text: String,
    pub until: Instant,
    pub error: bool,
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub id: usize,
    pub name: &'static str,
    pub role: &'static str,
    pub glyph: char,
    pub color: Color,
    pub opencode_agent: &'static str,
    pub desk: Pos,
    pub pos: Pos,
    pub path: VecDeque<Pos>,
    pub state: ActorState,
    pub session_id: Option<String>,
    pub bubble: Option<Bubble>,
    pub busy: bool,
    pub move_ticks: u8,
    pub last_line: String,
    pub stress: u8,
    pub coffee_until: Option<Instant>,
    pub roam_until: Option<Instant>,
    pub cafeteria_until: Option<Instant>,
    pub todo: Vec<String>,
    pub pending_approvals: Vec<String>,
}

fn default_task(role: &str) -> &'static str {
    match role {
        "Researcher" => "draft the research brief",
        "Programmer" | "Engineer" | "Backend Engineer" => "close the next code ticket",
        "Designer" | "UX Designer" | "UI Designer" => "update the design system",
        "Writer" | "Technical Writer" => "polish the release notes",
        "QA" | "QA Analyst" | "Test Engineer" | "QA Automation" => "run the regression suite",
        "DevOps Engineer" => "check the build pipeline",
        "Office Manager" | "Product Specialist" => "review the team status",
        "Data Analyst" => "refresh the metrics report",
        "Security Engineer" | "Pentester" | "Security Analyst" => "review the threat model",
        "Secretary" => "prepare the owner's updates",
        "Lab Technician" | "Cafeteria Staff" | "Receptionist" | "People Ops"
        | "Meeting Coordinator" | "Meeting Assistant" | "Executive Assistant" => {
            "handle today's requests"
        }
        _ => "finish assigned work",
    }
}

impl Actor {
    pub fn display_glyph(&self) -> char {
        if self.stress >= 2 {
            '😰'
        } else if self.state == ActorState::Walking {
            '🏃'
        } else if self.state == ActorState::Thinking {
            '🤔'
        } else if self.state == ActorState::Talking {
            '🗣'
        } else if self.state == ActorState::Drinking {
            '☕'
        } else {
            self.glyph
        }
    }

    pub fn office_staff() -> Vec<Self> {
        vec![
            Self::new(
                0,
                "Ada",
                "Researcher",
                Color::Cyan,
                "office-researcher",
                (9, 21),
            ),
            Self::new(
                1,
                "Byte",
                "Programmer",
                Color::Green,
                "office-programmer",
                (8, 9),
            ),
            Self::new(
                2,
                "Sketch",
                "Designer",
                Color::Magenta,
                "office-designer",
                (7, 13),
            ),
            Self::new(
                3,
                "Quill",
                "Writer",
                Color::Yellow,
                "office-writer",
                (54, 13),
            ),
            Self::new(4, "Scout", "QA", Color::LightRed, "office-qa", (48, 10)),
            Self::new(
                5,
                "Pixel",
                "UX Designer",
                Color::Rgb(255, 105, 180),
                "office-staff",
                (5, 13),
            ),
            Self::new(
                6,
                "Forge",
                "Backend Engineer",
                Color::Rgb(120, 220, 120),
                "office-staff",
                (12, 9),
            ),
            Self::new(
                7,
                "Relay",
                "DevOps Engineer",
                Color::Rgb(100, 200, 255),
                "office-staff",
                (52, 10),
            ),
            Self::new(
                8,
                "Atlas",
                "Engineer",
                Color::Rgb(160, 140, 255),
                "office-staff",
                (14, 9),
            ),
            Self::new(
                9,
                "North",
                "Product Specialist",
                Color::Rgb(255, 200, 100),
                "office-staff",
                (58, 12),
            ),
            Self::new(
                10,
                "Prism",
                "Data Analyst",
                Color::Rgb(120, 200, 200),
                "office-staff",
                (20, 3),
            ),
            Self::new(
                11,
                "Cipher",
                "Security Engineer",
                Color::Rgb(255, 120, 90),
                "office-staff",
                (26, 3),
            ),
            Self::new(
                12,
                "Tally",
                "Test Engineer",
                Color::Rgb(255, 160, 220),
                "office-staff",
                (56, 10),
            ),
            Self::new(
                13,
                "Probe",
                "QA Automation",
                Color::Rgb(200, 200, 200),
                "office-staff",
                (60, 10),
            ),
            Self::new(
                14,
                "Malfoid",
                "Secretary",
                Color::Rgb(150, 230, 180),
                "office-staff",
                (56, 3),
            ),
            Self::new(
                15,
                "Harmony",
                "People Ops",
                Color::Rgb(255, 180, 140),
                "office-staff",
                (59, 20),
            ),
            Self::new(
                16,
                "Manager",
                "Office Manager",
                Color::Rgb(255, 255, 140),
                "office-staff",
                (32, 12),
            ),
            Self::new(
                17,
                "Ghost",
                "Pentester",
                Color::Rgb(180, 180, 210),
                "office-staff",
                (6, 3),
            ),
            Self::new(
                18,
                "Vault",
                "Security Analyst",
                Color::Rgb(140, 200, 140),
                "office-staff",
                (30, 3),
            ),
            Self::new(
                19,
                "Scribe",
                "Meeting Coordinator",
                Color::Rgb(210, 180, 255),
                "office-staff",
                (54, 21),
            ),
            Self::new(
                20,
                "Echo",
                "Meeting Assistant",
                Color::Rgb(180, 220, 255),
                "office-staff",
                (28, 2),
            ),
            Self::new(
                21,
                "Stack",
                "Engineer",
                Color::Rgb(120, 240, 180),
                "office-staff",
                (16, 9),
            ),
            Self::new(
                22,
                "Muse",
                "UI Designer",
                Color::Rgb(255, 140, 200),
                "office-staff",
                (14, 13),
            ),
            Self::new(
                23,
                "Signal",
                "QA Analyst",
                Color::Rgb(255, 180, 100),
                "office-staff",
                (58, 10),
            ),
            Self::new(
                24,
                "Lex",
                "Technical Writer",
                Color::Rgb(220, 220, 120),
                "office-staff",
                (60, 13),
            ),
            Self::new(
                25,
                "Nova",
                "Researcher",
                Color::Rgb(120, 200, 240),
                "office-staff",
                (16, 21),
            ),
            Self::new(
                26,
                "Orbit",
                "Lab Technician",
                Color::Rgb(200, 160, 255),
                "office-staff",
                (5, 21),
            ),
            Self::new(
                27,
                "Barista",
                "Cafeteria Staff",
                Color::Rgb(255, 200, 160),
                "office-staff",
                (40, 21),
            ),
            Self::new(
                28,
                "Greeter",
                "Receptionist",
                Color::Rgb(255, 230, 180),
                "office-staff",
                (49, 21),
            ),
            Self::new(
                29,
                "Sentry",
                "Executive Assistant",
                Color::Rgb(200, 255, 200),
                "office-staff",
                (61, 3),
            ),
        ]
    }

    fn new(
        id: usize,
        name: &'static str,
        role: &'static str,
        color: Color,
        opencode_agent: &'static str,
        desk: Pos,
    ) -> Self {
        let glyph = HUMAN_GLYPHS[id % HUMAN_GLYPHS.len()];
        Self {
            id,
            name,
            role,
            glyph,
            color,
            opencode_agent,
            desk,
            pos: desk,
            path: VecDeque::new(),
            state: ActorState::Working,
            session_id: None,
            bubble: None,
            busy: false,
            move_ticks: 0,
            last_line: String::new(),
            stress: 0,
            coffee_until: None,
            roam_until: None,
            cafeteria_until: None,
            todo: vec![format!("{}", default_task(role))],
            pending_approvals: Vec::new(),
        }
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            ActorState::Idle => "idle",
            ActorState::Working => "working",
            ActorState::Walking => "walking",
            ActorState::Talking => "talking",
            ActorState::Thinking => "thinking",
            ActorState::Drinking => "drinking coffee",
        }
    }

    pub fn set_bubble(&mut self, text: String, seconds: u64, error: bool) {
        self.last_line = text.clone();
        self.bubble = Some(Bubble {
            text,
            until: Instant::now() + Duration::from_secs(seconds),
            error,
        });
    }

    pub fn go_to(&mut self, world: &World, target: Pos) {
        self.path = world.pathfind(self.pos, target);
        if !self.path.is_empty() {
            self.state = ActorState::Walking;
            self.move_ticks = 0;
        }
    }

    pub fn step(&mut self, world: &World) {
        if self.path.is_empty() {
            return;
        }
        if self.move_ticks > 0 {
            self.move_ticks -= 1;
            return;
        }
        if let Some(next) = self.path.pop_front() {
            if world.is_walkable(next) {
                self.pos = next;
            }
            self.move_ticks = MOVE_DELAY;
        }
        if self.path.is_empty() {
            self.state = ActorState::Idle;
        }
    }

    pub fn tick(&mut self, now: Instant) {
        let expired = self.bubble.as_ref().is_some_and(|b| now >= b.until);
        if expired {
            self.bubble = None;
            if self.state == ActorState::Talking {
                self.state = if self.path.is_empty() {
                    ActorState::Idle
                } else {
                    ActorState::Walking
                };
            }
        }
        if self.coffee_until.is_some_and(|until| now >= until) {
            self.coffee_until = None;
            if self.state == ActorState::Drinking {
                self.state = if self.path.is_empty() {
                    ActorState::Idle
                } else {
                    ActorState::Walking
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_glyph_reacts_to_state_and_stress() {
        let mut actor = Actor::office_staff().remove(0);
        assert_eq!(actor.display_glyph(), actor.glyph);

        actor.state = ActorState::Walking;
        assert_eq!(actor.display_glyph(), '🏃');

        actor.state = ActorState::Thinking;
        assert_eq!(actor.display_glyph(), '🤔');

        actor.stress = 2;
        assert_eq!(actor.display_glyph(), '😰');
    }
}
