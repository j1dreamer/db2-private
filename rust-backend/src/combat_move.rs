//! Deterministic path traversal used by the battle action manager.
use crate::combat_formula::{distance, Point};
#[derive(Debug)]
pub enum MoveError {
    Invalid,
}
pub struct Movement {
    pub path: Vec<Point>,
    pub speed: f64,
    pub position: Point,
    pub index: usize,
    pub finished: bool,
}
impl Movement {
    pub fn new(path: Vec<Point>, speed: f64) -> Result<Self, MoveError> {
        if path.len() < 2
            || !speed.is_finite()
            || speed < 0.0
            || path.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            return Err(MoveError::Invalid);
        }
        let position = path[0];
        Ok(Self {
            path,
            speed,
            position,
            index: 1,
            finished: false,
        })
    }
    /// Returns whether the original engine would emit a forced stop on this tick.
    pub fn update(&mut self, dt: f64) -> Result<bool, MoveError> {
        if self.finished || !dt.is_finite() || dt < 0.0 {
            return Err(MoveError::Invalid);
        }
        let mut remaining = self.speed * dt;
        if !remaining.is_finite() {
            return Err(MoveError::Invalid);
        }
        let mut pos = self.position;
        let mut idx = self.index;
        let mut target = *self.path.get(idx).ok_or(MoveError::Invalid)?;
        let mut len = distance(pos, target);
        let mut stopped = false;
        while remaining > 0.0 {
            if len <= remaining {
                remaining -= len;
                pos = target;
                idx += 1;
                if idx >= self.path.len() {
                    self.finished = true;
                    stopped = true;
                    break;
                }
                target = self.path[idx];
                len = distance(pos, target)
            } else {
                len -= remaining;
                let full = distance(pos, target);
                pos = Point {
                    x: target.x - (target.x - pos.x) * (len / full),
                    y: target.y - (target.y - pos.y) * (len / full),
                };
                remaining = 0.0;
            }
        }
        self.position = pos;
        self.index = idx;
        Ok(stopped)
    }
}
