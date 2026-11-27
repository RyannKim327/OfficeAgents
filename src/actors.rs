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
                (8, 3),
            ),
            Self::new(
                1,
                "Byte",
                "Programmer",
                Color::Green,
                "office-programmer",
                (8, 21),
            ),
            Self::new(
                2,
                "Sketch",
                "Designer",
                Color::Magenta,
                "office-designer",
                (5, 9),
            ),
            Self::new(
                3,
                "Quill",
                "Writer",
                Color::Yellow,
                "office-writer",
                (56, 9),
            ),
            Self::new(4, "Scout", "QA", Color::LightRed, "office-qa", (48, 21)),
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
                (12, 21),
            ),
            Self::new(
                7,
                "Relay",
                "DevOps Engineer",
                Color::Rgb(100, 200, 255),
                "office-staff",
                (50, 9),
            ),
            Self::new(
                8,
                "Atlas",
                "Engineering Manager",
                Color::Rgb(160, 140, 255),
                "office-staff",
                (25, 11),
            ),
            Self::new(
                9,
                "North",
                "Product Manager",
                Color::Rgb(255, 200, 100),
                "office-staff",
                (56, 13),
            ),
            Self::new(
                10,
                "Prism",
                "Data Analyst",
                Color::Rgb(120, 200, 200),
                "office-staff",
                (12, 3),
            ),
            Self::new(
                11,
                "Cipher",
                "Security Engineer",
                Color::Rgb(255, 120, 90),
                "office-staff",
                (35, 11),
            ),
            Self::new(
                12,
                "Tally",
                "Test Engineer",
                Color::Rgb(255, 160, 220),
                "office-staff",
                (54, 21),
            ),
            Self::new(
                13,
                "Probe",
                "QA Automation",
                Color::Rgb(200, 200, 200),
                "office-staff",
                (39, 14),
            ),
            Self::new(
                14,
                "Mabel",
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
                (29, 14),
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
        }
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            ActorState::Idle => "idle",
            ActorState::Working => "working",
            ActorState::Walking => "walking",
            ActorState::Talking => "talking",
            ActorState::Thinking => "thinking",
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
