use ratatui::style::{Color, Modifier, Style};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub type Pos = (i16, i16);

pub const WORLD_W: i16 = 64;
pub const WORLD_H: i16 = 24;

pub const FLOOR: char = '·';

#[derive(Clone, Copy)]
struct Decor {
    ch: char,
}

pub struct RoomLabel {
    pub pos: Pos,
    pub text: &'static str,
}

pub struct World {
    walls: Vec<Vec<bool>>,
    decor: BTreeMap<Pos, Decor>,
    labels: Vec<RoomLabel>,
}

impl World {
    pub fn new() -> Self {
        let mut walls = vec![vec![false; WORLD_W as usize]; WORLD_H as usize];

        for x in 0..WORLD_W {
            walls[0][x as usize] = true;
            walls[(WORLD_H - 1) as usize][x as usize] = true;
        }
        for y in 0..WORLD_H {
            walls[y as usize][0] = true;
            walls[y as usize][(WORLD_W - 1) as usize] = true;
        }
        for y in 1..=4 {
            walls[y as usize][32] = true;
        }
        for y in 19..=22 {
            walls[y as usize][32] = true;
        }
        for x in 1..WORLD_W - 1 {
            walls[5][x as usize] = true;
            walls[18][x as usize] = true;
        }
        for x in [21, 42] {
            walls[5][x as usize] = false;
            walls[18][x as usize] = false;
        }
        for y in 6..=17 {
            walls[y as usize][19] = true;
            walls[y as usize][44] = true;
        }
        for y in [8, 15] {
            walls[y as usize][19] = false;
            walls[y as usize][44] = false;
        }
        for x in 22..=41 {
            walls[8][x as usize] = true;
            walls[15][x as usize] = true;
        }
        for y in 9..=14 {
            walls[y as usize][22] = true;
            walls[y as usize][41] = true;
        }
        for x in [26, 38] {
            walls[8][x as usize] = false;
            walls[15][x as usize] = false;
        }
        for y in [10, 13] {
            walls[y as usize][22] = false;
            walls[y as usize][41] = false;
        }
        for y in 9..=14 {
            walls[y as usize][32] = true;
        }
        walls[11][32] = false;

        let mut decor = BTreeMap::new();
        let mut put = |x: i16, y: i16, ch: char| {
            decor.insert((x, y), Decor { ch });
        };

        for &(x, y) in &[
            (9, 3),
            (13, 3),
            (49, 3),
            (55, 3),
            (6, 9),
            (6, 13),
            (57, 9),
            (57, 13),
            (9, 21),
            (13, 21),
            (49, 21),
            (55, 21),
            (26, 11),
            (30, 14),
            (36, 11),
            (40, 14),
        ] {
            put(x, y, '💻');
        }
        for &(x, y) in &[(28, 6), (38, 17), (24, 7), (40, 16)] {
            put(x, y, '▥');
        }
        for &(x, y) in &[(22, 7), (42, 7), (22, 16), (42, 16)] {
            put(x, y, '☕');
        }
        for &(x, y) in &[(5, 15), (58, 15), (5, 20), (58, 20)] {
            put(x, y, '♣');
        }

        Self {
            walls,
            decor,
            labels: vec![
                RoomLabel {
                    pos: (3, 2),
                    text: "RESEARCH LAB",
                },
                RoomLabel {
                    pos: (49, 2),
                    text: "OWNER OFFICE",
                },
                RoomLabel {
                    pos: (20, 6),
                    text: "HALLWAY",
                },
                RoomLabel {
                    pos: (3, 7),
                    text: "UI/UX STUDIO",
                },
                RoomLabel {
                    pos: (51, 7),
                    text: "DOCUMENTATION",
                },
                RoomLabel {
                    pos: (23, 9),
                    text: "RECEPTION",
                },
                RoomLabel {
                    pos: (33, 9),
                    text: "MEETING",
                },
                RoomLabel {
                    pos: (3, 20),
                    text: "ENGINEERING",
                },
                RoomLabel {
                    pos: (51, 20),
                    text: "QA & TESTING",
                },
            ],
        }
    }

    pub fn is_walkable(&self, pos: Pos) -> bool {
        let (x, y) = pos;
        if x < 0 || y < 0 || x >= WORLD_W || y >= WORLD_H {
            return false;
        }
        !self.walls[y as usize][x as usize]
    }

    pub fn is_wall(&self, pos: Pos) -> bool {
        let (x, y) = pos;
        x >= 0 && y >= 0 && x < WORLD_W && y < WORLD_H && self.walls[y as usize][x as usize]
    }

    pub fn wall_horizontal_fill(&self, pos: Pos) -> char {
        let (x, y) = pos;
        if self.is_wall((x - 1, y)) || self.is_wall((x + 1, y)) {
            '─'
        } else {
            ' '
        }
    }

    fn wall_glyph(&self, pos: Pos) -> char {
        let (x, y) = pos;
        if self.is_wall((x - 1, y)) || self.is_wall((x + 1, y)) {
            '─'
        } else {
            '│'
        }
    }

    pub fn symbol_at(&self, pos: Pos) -> (char, Style) {
        if !self.is_walkable(pos) {
            return (
                self.wall_glyph(pos),
                Style::default()
                    .fg(Color::Gray)
                    .bg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            );
        }
        if let Some(d) = self.decor.get(&pos) {
            return (d.ch, Style::default().fg(Color::White).bg(Color::Black));
        }
        (FLOOR, Style::default().fg(Color::DarkGray).bg(Color::Black))
    }

    pub fn label_at(&self, pos: Pos) -> Option<&'static str> {
        self.labels.iter().find(|l| l.pos == pos).map(|l| l.text)
    }

    pub fn room_at(&self, pos: Pos) -> Option<&'static str> {
        let (x, y) = pos;
        if !(0..WORLD_W).contains(&x) || !(0..WORLD_H).contains(&y) {
            return None;
        }
        if (22..=41).contains(&x) && (8..=15).contains(&y) {
            return Some(if x < 32 { "reception" } else { "meeting room" });
        }
        if (19..=44).contains(&x) && (6..=17).contains(&y) {
            return Some("hallway");
        }
        Some(if y <= 4 {
            if x < 32 {
                "research lab"
            } else {
                "owner office"
            }
        } else if y >= 19 {
            if x < 32 {
                "engineering"
            } else {
                "QA & testing"
            }
        } else if x <= 18 {
            "UI/UX studio"
        } else {
            "documentation"
        })
    }

    pub fn pathfind(&self, from: Pos, to: Pos) -> VecDeque<Pos> {
        let empty = VecDeque::new();
        if !self.is_walkable(from) || !self.is_walkable(to) || from == to {
            return empty;
        }

        let mut visited: HashSet<Pos> = HashSet::new();
        let mut previous: HashMap<Pos, Pos> = HashMap::new();
        let mut queue: VecDeque<Pos> = VecDeque::new();
        visited.insert(from);
        queue.push_back(from);

        while let Some(current) = queue.pop_front() {
            for next in self.neighbors(current) {
                if visited.contains(&next) {
                    continue;
                }
                visited.insert(next);
                previous.insert(next, current);
                if next == to {
                    let mut path = VecDeque::new();
                    let mut cursor = to;
                    while cursor != from {
                        path.push_front(cursor);
                        cursor = *previous.get(&cursor).expect("visited node has a parent");
                    }
                    return path;
                }
                queue.push_back(next);
            }
        }

        empty
    }

    pub fn neighbors(&self, pos: Pos) -> Vec<Pos> {
        let (x, y) = pos;
        [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)]
            .into_iter()
            .filter(|p| self.is_walkable(*p))
            .collect()
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doors_connect_all_rooms() {
        let world = World::new();
        for door in [
            (21, 5),
            (42, 5),
            (21, 18),
            (42, 18),
            (19, 8),
            (19, 15),
            (44, 8),
            (44, 15),
            (26, 8),
            (38, 8),
            (26, 15),
            (38, 15),
            (22, 10),
            (22, 13),
            (41, 10),
            (41, 13),
            (32, 11),
        ] {
            assert!(world.is_walkable(door), "door {door:?} is blocked");
        }
        assert!(!world.is_walkable((32, 5)));
        assert!(!world.is_walkable((32, 12)));
    }

    #[test]
    fn walls_use_plain_lines() {
        let world = World::new();
        for pos in [
            (0, 0),
            (63, 0),
            (0, 23),
            (63, 23),
            (30, 5),
            (20, 5),
            (22, 5),
        ] {
            assert_eq!(world.symbol_at(pos).0, '─', "wall {pos:?} is not plain");
        }
        for pos in [(19, 6), (19, 7), (19, 9)] {
            assert_eq!(world.symbol_at(pos).0, '│', "wall {pos:?} is not plain");
        }
    }

    #[test]
    fn center_holds_reception_and_meeting_with_walkable_hallway() {
        let world = World::new();
        assert_eq!(world.room_at((25, 11)), Some("reception"));
        assert_eq!(world.room_at((36, 11)), Some("meeting room"));
        assert_eq!(world.room_at((32, 7)), Some("hallway"));
        assert_eq!(world.room_at((10, 3)), Some("research lab"));
        assert_eq!(world.room_at((54, 3)), Some("owner office"));
        assert_eq!(world.room_at((10, 21)), Some("engineering"));
        assert_eq!(world.room_at((54, 21)), Some("QA & testing"));
        assert_eq!(world.room_at((10, 10)), Some("UI/UX studio"));
        assert_eq!(world.room_at((54, 10)), Some("documentation"));
    }

    #[test]
    fn pathfind_crosses_the_office() {
        let world = World::new();
        let path = world.pathfind((5, 3), (55, 21));
        assert!(!path.is_empty());
        assert_eq!(path.back(), Some(&(55, 21)));
        assert!(path.iter().all(|p| world.is_walkable(*p)));
    }
}
