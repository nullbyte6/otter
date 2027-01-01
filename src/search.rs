//! What the search bar looks for and which of the places found is the current one.

use otter_core::{Position, Session};

/// A search in the history of the active tab.
#[derive(Default)]
pub struct Search {
    query: String,
    matches: Vec<(Position, Position)>,
    current: usize,
}

impl Search {
    /// Looks for another text, going to its newest place.
    pub fn look_for(&mut self, query: &str, session: &Session) {
        self.query = query.to_string();
        self.matches = session.find(query);
        self.current = self.matches.len().saturating_sub(1);
        self.reveal(session);
    }

    /// Goes some places towards the newest match, or towards the oldest when negative,
    /// going around the ends.
    pub fn step(&mut self, places: isize, session: &Session) {
        self.refresh(session);
        let count: isize = self.matches.len() as isize;
        if count > 0 {
            self.current = (self.current as isize + places).rem_euclid(count) as usize;
            self.reveal(session);
        }
    }

    /// Looks again, as the shell may have drawn since, staying on the current place.
    pub fn refresh(&mut self, session: &Session) {
        let chosen: Option<(Position, Position)> = self.matches.get(self.current).copied();
        self.matches = session.find(&self.query);
        self.current = chosen
            .and_then(|chosen: (Position, Position)| {
                self.matches
                    .iter()
                    .position(|found: &(Position, Position)| *found == chosen)
            })
            .unwrap_or(self.matches.len().saturating_sub(1));
    }

    /// The places found, each with whether it is the current one.
    pub fn matches(&self) -> impl Iterator<Item = ((Position, Position), bool)> {
        self.matches
            .iter()
            .enumerate()
            .map(|(index, found): (usize, &(Position, Position))| (*found, index == self.current))
    }

    /// How far the current place is among the found ones, as the bar shows it.
    pub fn count(&self) -> String {
        if self.query.is_empty() {
            String::new()
        } else if self.matches.is_empty() {
            "0/0".to_string()
        } else {
            format!("{}/{}", self.current + 1, self.matches.len())
        }
    }

    /// Moves the view to the current place.
    fn reveal(&self, session: &Session) {
        if let Some((start, _)) = self.matches.get(self.current) {
            session.reveal(start.line);
        }
    }
}
