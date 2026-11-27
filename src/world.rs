use ratatui::style::{Color, Modifier, Style};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub type Pos = (i16, i16);

pub const WORLD_W: i16 = 64;
pub const WORLD_H: i16 = 24;

pub const FLOOR: char = ' ';

pub const COFFEE_STATIONS: [Pos; 3] = [(44, 20), (56, 20), (42, 16)];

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

        for x in 1..WORLD_W - 1 {
            walls[5][x as usize] = true;
            walls[18][x as usize] = true;
        }
        for x in [25, 42] {
            walls[5][x as usize] = false;
        }
        for x in [25, 40] {
            walls[18][x as usize] = false;
        }

        for y in 6..=17 {
            walls[y as usize][19] = true;
            walls[y as usize][46] = true;
        }
        for y in [8, 15] {
            walls[y as usize][19] = false;
            walls[y as usize][46] = false;
        }

        for x in 1..=18 {
            walls[11][x as usize] = true;
        }
        for x in 47..=62 {
            walls[11][x as usize] = true;
        }
        for y in 19..=22 {
            walls[y as usize][32] = true;
        }

        for y in 1..=4 {
            walls[y as usize][32] = true;
            walls[y as usize][55] = true;
        }
        walls[3][55] = false;

        let mut decor = BTreeMap::new();
        let mut put = |x: i16, y: i16, ch: char| {
            decor.insert((x, y), Decor { ch });
        };

        for &(x, y) in &[
            (9, 3),
            (13, 3),
            (24, 3),
            (28, 3),
            (44, 3),
            (49, 3),
            (59, 3),
            (6, 9),
            (6, 13),
            (12, 9),
            (12, 13),
            (50, 9),
            (50, 13),
            (56, 9),
            (56, 13),
            (9, 21),
            (13, 21),
            (49, 21),
            (55, 21),
        ] {
            put(x, y, '💻');
        }
        for &(x, y) in &[(20, 6), (40, 17), (24, 7), (38, 16), (52, 7), (58, 7)] {
            put(x, y, '▥');
        }
        for pos in COFFEE_STATIONS {
            put(pos.0, pos.1, '☕');
        }
        for &(x, y) in &[(5, 15), (17, 15), (49, 15), (61, 15), (5, 20), (61, 20)] {
            put(x, y, '♣');
        }
        for &(x, y) in &[(32, 8), (31, 9), (32, 9), (33, 9), (32, 10)] {
            put(x, y, if (x + y) % 2 == 0 { '♠' } else { '♣' });
        }
        for &(x, y) in &[(42, 2), (43, 2), (44, 2), (45, 2)] {
            put(x, y, '▤');
        }
        for &(x, y) in &[
            (34, 1), (36, 1), (50, 1), (52, 1), (54, 1), (36, 2), (40, 2), (41, 2),
            (46, 2), (47, 2), (50, 2), (36, 3), (50, 3), (34, 4), (36, 4), (38, 4),
            (40, 4), (46, 4), (48, 4), (50, 4), (52, 4), (54, 4),
        ] {
            put(x, y, '▭');
        }
        for &(x, y) in &[(36, 21), (37, 21), (38, 21), (39, 21)] {
            put(x, y, '═');
        }
        for &(x, y) in &[
            (45, 21), (46, 21), (50, 21), (51, 21), (57, 21), (58, 21),
        ] {
            put(x, y, '▭');
        }

        Self {
            walls,
            decor,
            labels: vec![
                RoomLabel {
                    pos: (3, 2),
                    text: "SECURITY",
                },
                RoomLabel {
                    pos: (20, 2),
                    text: "PENTEST",
                },
                RoomLabel {
                    pos: (34, 2),
                    text: "MEETING ROOM",
                },
                RoomLabel {
                    pos: (56, 2),
                    text: "OWNER",
                },
                RoomLabel {
                    pos: (20, 6),
                    text: "HALLWAY",
                },
                RoomLabel {
                    pos: (3, 7),
                    text: "ENGINEERING",
                },
                RoomLabel {
                    pos: (3, 14),
                    text: "UI/UX",
                },
                RoomLabel {
                    pos: (48, 7),
                    text: "QA TEST",
                },
                RoomLabel {
                    pos: (48, 14),
                    text: "DOCUMENTATION",
                },
                RoomLabel {
                    pos: (5, 20),
                    text: "RESEARCH LAB",
                },
                RoomLabel {
                    pos: (48, 20),
                    text: "RECEPTION",
                },
                RoomLabel {
                    pos: (48, 21),
                    text: "CAFETERIA",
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
        if y <= 4 {
            return Some(if x < 32 {
                "pentest lab"
            } else if x < 55 {
                "meeting room"
            } else {
                "owner office"
            });
        }
        if y >= 19 {
            return Some(if x < 32 {
                "research lab"
            } else {
                "reception"
            });
        }
        if (19..=46).contains(&x) {
            return Some("hallway");
        }
        Some(if x < 19 {
            if y <= 11 {
                "engineering"
            } else {
                "UI/UX studio"
            }
        } else if y <= 11 {
            "QA test"
        } else {
            "documentation"
        })
    }

    pub fn coffee_near(&self, pos: Pos) -> Option<Pos> {
        COFFEE_STATIONS
            .into_iter()
            .min_by_key(|station| {
                let dx = i32::from((station.0 - pos.0).abs());
                let dy = i32::from((station.1 - pos.1).abs());
                dx + dy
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
            (25, 5),
            (42, 5),
            (25, 18),
            (40, 18),
            (19, 8),
            (19, 15),
            (46, 8),
            (46, 15),
            (55, 3),
        ] {
            assert!(world.is_walkable(door), "door {door:?} is blocked");
        }
        assert!(world.is_wall((32, 2)));
        assert!(world.is_wall((15, 5)));
        assert!(world.is_wall((9, 18)));
        assert!(world.is_wall((55, 18)));
        assert!(world.is_wall((32, 18)));
        assert!(world.is_wall((55, 2)));
        assert!(world.is_wall((9, 11)));
        assert!(world.is_wall((55, 11)));
        assert!(world.is_wall((32, 21)));
    }

    #[test]
    fn every_door_opens_onto_the_hallway_except_the_owner_office() {
        let world = World::new();
        let hallway_doors = [
            (25, 5),
            (42, 5),
            (25, 18),
            (40, 18),
            (19, 8),
            (19, 15),
            (46, 8),
            (46, 15),
        ];
        for door in hallway_doors {
            let rooms: Vec<&str> = world
                .neighbors(door)
                .into_iter()
                .filter_map(|pos| world.room_at(pos))
                .collect();
            assert!(
                rooms.contains(&"hallway"),
                "door {door:?} does not open onto hallway: {rooms:?}"
            );
            assert!(
                rooms.iter().any(|room| *room != "hallway"),
                "door {door:?} does not lead into a room: {rooms:?}"
            );
        }
        let owner_door_rooms: Vec<&str> = world
            .neighbors((55, 3))
            .into_iter()
            .filter_map(|pos| world.room_at(pos))
            .collect();
        assert!(owner_door_rooms.contains(&"meeting room"));
        assert!(owner_door_rooms.contains(&"owner office"));
        assert!(!owner_door_rooms.contains(&"hallway"));
    }

    #[test]
    fn owner_office_is_only_reachable_through_the_meeting_room() {
        let world = World::new();
        assert_eq!(world.room_at((59, 3)), Some("owner office"));
        assert_eq!(world.room_at((44, 3)), Some("meeting room"));
        for y in 1..=4 {
            if y != 3 {
                assert!(world.is_wall((55, y)), "missing wall at (55, {y})");
            }
        }
        let path = world.pathfind((42, 6), (59, 3));
        assert!(
            path.iter()
                .any(|pos| world.room_at(*pos) == Some("meeting room"))
        );
    }

    #[test]
    fn merged_rooms_have_the_requested_locations() {
        let world = World::new();
        assert_eq!(world.room_at((10, 9)), Some("engineering"));
        assert_eq!(world.room_at((10, 13)), Some("UI/UX studio"));
        assert_eq!(world.room_at((55, 9)), Some("QA test"));
        assert_eq!(world.room_at((55, 13)), Some("documentation"));
        assert_eq!(world.room_at((44, 3)), Some("meeting room"));
        assert_eq!(world.room_at((59, 3)), Some("owner office"));
        assert_eq!(world.room_at((10, 21)), Some("research lab"));
        assert_eq!(world.room_at((55, 21)), Some("reception"));
        assert_eq!(world.room_at((15, 3)), Some("pentest lab"));
        assert_eq!(world.room_at((55, 21)), Some("reception"));
        assert_eq!(world.room_at((32, 7)), Some("hallway"));
    }

    #[test]
    fn meeting_room_is_bigger_than_owner_office() {
        let area = |x0: i16, x1: i16| (x1 - x0 + 1) * 4;
        assert!(area(33, 54) > area(56, 62));
    }

    #[test]
    fn coffee_stations_are_fixed_and_nearby_lookup_works() {
        let world = World::new();
        for pos in COFFEE_STATIONS {
            assert_eq!(world.symbol_at(pos).0, '☕');
        }
        assert_eq!(world.coffee_near((45, 20)), Some((44, 20)));
        assert_eq!(world.coffee_near((40, 16)), Some((42, 16)));
    }

    #[test]
    fn hallway_tree_and_room_furniture_are_visible() {
        let world = World::new();
        for pos in [(32, 8), (31, 9), (32, 9), (33, 9), (32, 10)] {
            assert!(matches!(world.symbol_at(pos).0, '♠' | '♣'));
        }
        for pos in [(42, 2), (43, 2), (44, 2), (45, 2)] {
            assert_eq!(world.symbol_at(pos).0, '▤');
        }
        for pos in [(40, 2), (46, 2), (36, 3), (50, 3)] {
            assert_eq!(world.symbol_at(pos).0, '▭');
        }
        for pos in [(36, 21), (37, 21), (38, 21), (39, 21)] {
            assert_eq!(world.symbol_at(pos).0, '═');
        }
        for pos in [(45, 21), (50, 21), (57, 21)] {
            assert_eq!(world.symbol_at(pos).0, '▭');
        }
    }

    #[test]
    fn walls_use_plain_lines() {
        let world = World::new();
        for pos in [(0, 0), (63, 0), (0, 23), (63, 23), (30, 5), (20, 5)] {
            assert_eq!(world.symbol_at(pos).0, '─', "wall {pos:?} is not plain");
        }
        for pos in [(19, 6), (19, 7), (19, 9)] {
            assert_eq!(world.symbol_at(pos).0, '│', "wall {pos:?} is not plain");
        }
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
