pub use glam::{Vec2, vec2};
use std::{collections::VecDeque, time::Duration};
pub struct Object {
    pub name: String,
    pub position: Vec2,
    pub children: Vec<Object>,
}
impl Object {
    pub fn find(&self, name: &str) -> Option<Vec2> {
        if self.name == name {
            return Some(self.position);
        }
        self.children
            .iter()
            .find_map(|o| o.find(name))
            .map(|p| p + self.position)
    }
}
pub struct Region(pub Vec<Vec2>);
impl Region {
    pub fn contains(&self, p: Vec2) -> bool {
        let mut inside = false;
        for (&a, &b) in self.0.iter().zip(self.0.iter().cycle().skip(1)) {
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside
            }
        }
        inside
    }
    pub fn rect(at: Vec2, w: f32, h: f32) -> Self {
        Self(vec![
            at,
            at + vec2(w, 0.),
            at + vec2(w, h),
            at + vec2(0., h),
        ])
    }
}
pub fn route(edges: &[Vec<usize>], start: usize, goal: usize) -> Option<VecDeque<usize>> {
    if goal >= edges.len() || start >= edges.len() {
        return None;
    }
    let mut prev = vec![None; edges.len()];
    prev[start] = Some(start);
    let mut q = VecDeque::from([start]);
    while let Some(i) = q.pop_front() {
        if i == goal {
            let mut path = VecDeque::new();
            let mut j = i;
            while j != start {
                path.push_front(j);
                j = prev[j]?;
            }
            return Some(path);
        }
        for &j in &edges[i] {
            if j < edges.len() && prev[j].is_none() {
                prev[j] = Some(i);
                q.push_back(j);
            }
        }
    }
    None
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Dark,
    Carrying,
    Igniting,
    Lit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    NeedLens,
    PickedUp,
    Installed,
    BeaconOn,
}
pub const STEP: Duration = Duration::from_millis(10);
const PATH: [Vec2; 5] = [
    vec2(207., 438.),
    vec2(310., 438.),
    vec2(490., 438.),
    vec2(570., 398.),
    vec2(702., 366.),
];
pub struct Game {
    pub actor: Object,
    pub state: State,
    events: VecDeque<Event>,
    path: VecDeque<usize>,
    at: usize,
    delay: u32,
    remaining: Duration,
    pub ticks: u64,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            actor: Object {
                name: "keeper".into(),
                position: PATH[0],
                children: vec![Object {
                    name: "hand".into(),
                    position: vec2(9., -21.),
                    children: vec![],
                }],
            },
            state: State::Dark,
            events: VecDeque::new(),
            path: VecDeque::new(),
            at: 0,
            delay: 0,
            remaining: Duration::ZERO,
            ticks: 0,
        }
    }
}
impl Game {
    pub fn event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }
    pub fn click(&mut self, p: Vec2) {
        if Region::rect(vec2(274., 362.), 80., 100.).contains(p) {
            self.go(false)
        } else if Region::rect(vec2(644., 81.), 130., 324.).contains(p) {
            self.go(true)
        }
    }
    pub fn go(&mut self, tower: bool) {
        if matches!(self.state, State::Lit | State::Igniting) {
            return;
        }
        let goal = if tower { 4 } else { 1 };
        let graph = [vec![1], vec![0, 2], vec![1, 3], vec![2, 4], vec![3]];
        self.path = route(&graph, self.at, goal).unwrap();
        if self.actor.position != PATH[self.at] || self.path.is_empty() {
            self.path.push_front(self.at)
        }
    }
    pub fn advance(&mut self, elapsed: Duration) {
        self.remaining += elapsed;
        while self.remaining >= STEP {
            self.remaining -= STEP;
            self.step()
        }
    }
    fn step(&mut self) {
        self.ticks += 1;
        if self.delay > 0 {
            self.delay -= 1;
            if self.delay == 0 {
                self.state = State::Lit;
                self.events.push_back(Event::BeaconOn)
            }
        }
        let Some(&next) = self.path.front() else {
            return;
        };
        let delta = PATH[next] - self.actor.position;
        if delta.length() > 2.5 {
            self.actor.position += 2.5 * delta.normalize();
            return;
        }
        self.actor.position = PATH[next];
        self.at = next;
        self.path.pop_front();
        if self.path.is_empty() {
            match (next, self.state) {
                (1, State::Dark) => {
                    self.state = State::Carrying;
                    self.events.push_back(Event::PickedUp)
                }
                (4, State::Dark) => self.events.push_back(Event::NeedLens),
                (4, State::Carrying) => {
                    self.state = State::Igniting;
                    self.delay = 90;
                    self.events.push_back(Event::Installed)
                }
                _ => {}
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quest() {
        for frames in [1, 10, 40, 100] {
            let mut g = Game::default();
            g.click(vec2(301., 407.));
            g.advance(Duration::from_secs(1));
            assert_eq!(g.event(), Some(Event::PickedUp));
            g.click(vec2(710., 234.));
            for _ in 0..frames {
                g.advance(Duration::from_millis(4000 / frames))
            }
            assert_eq!(g.event(), Some(Event::Installed));
            assert_eq!(g.event(), Some(Event::BeaconOn));
            assert_eq!(g.ticks, 500);
            assert_eq!(g.state, State::Lit);
        }
    }
    #[test]
    fn missing() {
        let mut g = Game::default();
        g.go(true);
        g.advance(Duration::from_secs(3));
        assert_eq!(g.event(), Some(Event::NeedLens));
        assert!(route(&[vec![0], vec![]], 0, 1).is_none());
    }
}
