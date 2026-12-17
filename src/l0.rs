//! Read-only rule interpretation for the bounded movement fixture.
use crate::model::*;

pub fn movement(s: &Snapshot, actor: ActorId) -> Result<Movement, Reason> {
    let u = s.units.get(&actor).ok_or(Reason::InsufficientEvidence)?;
    let r = s.rules.get(&u.type_id).ok_or(Reason::InsufficientEvidence)?;
    if !r.movement_speed.is_finite() || r.movement_speed < 0.0 {
        return Err(Reason::InsufficientEvidence);
    }
    if r.movement_speed == 0.0 { return Err(Reason::UnavailableNow); }
    match u.move_available {
        Some(true) => u.movement.ok_or(Reason::InsufficientEvidence),
        Some(false) => Err(Reason::UnavailableNow),
        None => Err(Reason::InsufficientEvidence),
    }
}

pub fn legal_cell(s: &Snapshot, mode: Movement, p: Point) -> bool {
    s.contains(p) && (mode == Movement::Air || !s.blocked_ground.contains(&p))
}

pub fn neighbors(s: &Snapshot, mode: Movement, p: Point) -> Vec<Point> {
    // A bounded, four-connected grid is a fixture, not SC2 pathing.
    let mut result = Vec::with_capacity(4);
    for (dx, dy) in [(1, 0), (0, -1), (0, 1), (-1, 0)] {
        if let (Some(x), Some(y)) = (p.x.checked_add(dx), p.y.checked_add(dy)) {
            let q = Point::new(x, y);
            if legal_cell(s, mode, q) { result.push(q); }
        }
    }
    result
}
