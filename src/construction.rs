//! SC2-P03/P04: one typed structure attempt, delegated builder, bounded placement search.
use crate::{economy::{self as e, Pos}, production::{Cost, Attribution}};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub cost: Cost,
    pub available: bool,
    pub supply_provided: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Builder {
    pub ability: Option<bool>,
    // Native evidence: only idle or single mineral gather order, no cargo.
    pub interruptible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Site {
    pub pos: Pos,
    pub visible: bool,
    pub placement_ok: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Pylon { pub pos: Pos, pub progress: f32 }

#[derive(Debug, Clone)]
pub struct Observation {
    pub frame: u64,
    pub rule: Option<Rule>,
    pub builders: BTreeMap<u64, Builder>,
    // Missing worker entry = no fresh placement query; empty = searched,
    // no accepted candidate. Queries are worker-specific.
    pub sites: BTreeMap<u64, Vec<Site>>,
    pub pylons: BTreeMap<u64, Pylon>,
    pub power_sources: BTreeMap<u64, f32>,
    pub supply_cap: u32,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Pylon, Gateway }

// Internal normalized observation, shared by both construction tasks.
// Gateway powered tags are actual native observations, not predicted power.
#[derive(Debug, Clone)]
pub(crate) struct BuildView {
    pub frame: u64,
    pub rule: Option<Rule>,
    pub builders: BTreeMap<u64, Builder>,
    pub sites: BTreeMap<u64, Vec<Site>>,
    pub structures: BTreeMap<u64, Pylon>,
    pub power_sources: BTreeMap<u64, f32>,
    pub powered: BTreeSet<u64>,
    pub supply_cap: u32,
}
impl From<&Observation> for BuildView {
    fn from(o: &Observation) -> Self {
        Self { frame:o.frame, rule:o.rule, builders:o.builders.clone(), sites:o.sites.clone(),
            structures:o.pylons.clone(), power_sources:o.power_sources.clone(),
            powered:BTreeSet::new(), supply_cap:o.supply_cap }
    }
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub id: u64,
    pub fixed_base: u64,
    pub allowed_builders: BTreeSet<u64>,
    pub min_radius: f32,
    pub max_radius: f32,
    pub budget: Cost,
    pub deadline: u64,
    // L1 explicitly decides which spending task gets first access.
    pub priority: Priority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority { PylonFirst, ProbeFirst }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    InvalidDecision, Unauthorized, Stale, Inactive, BaseUnavailable,
    UnknownRule, RuleUnavailable, BudgetExceeded, NoEligibleBuilder,
    UnknownAbility, AbilityUnavailable,
    UnknownPlacement, NoAcceptedSite, DependencyUnavailable, Deadline, StartUnconfirmed,
    BuilderLost, StructureLost, EffectUnconfirmed, SdkNotCalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Waiting, AwaitingStart, Warping, Completed, Paused(Block), Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Intent {
    pub task: u64, pub frame: u64, pub worker: u64, pub site: Pos, pub cost: Cost,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attempt {
    pub builder: u64,
    pub site: Pos,
    pub frame: u64,
    pub cost: Cost,
    pub supply_cap_before: u32,
    pub supply_provided: f32,
    pub sdk_returned: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Evidence {
    pub tag: u64,
    pub start_frame: u64,
    pub last_seen_frame: u64,
    pub ready_frame: Option<u64>,
    pub power_frame: Option<u64>,
    pub supply_cap: u32,
    pub accepted_frame: Option<u64>,
    pub attribution: Attribution,
}

pub struct Construction {
    decision: Decision,
    kind: Kind,
    status: Status,
    frame: u64,
    attempt: Option<Attempt>,
    baseline: BTreeSet<u64>,
    evidence: Option<Evidence>,
    transferred: Option<u64>,
}

// L0: current candidate facts, not a guarantee that a native command
// will be accepted. No path/placement knowledge from fogged locations.
fn eligible_site(d: &Decision, o: &BuildView, center: Pos, site: &Site) -> bool {
    let r = center.distance2(site.pos);
    center.valid() && site.pos.valid() && site.visible && site.placement_ok
        && r >= f64::from(d.min_radius).powi(2)
        && r <= f64::from(d.max_radius).powi(2)
        && !o.structures.values().any(|p| p.pos.valid() && p.pos.distance2(site.pos) <= 0.25_f64.powi(2))
}

impl Construction {
    pub(crate) fn new(d: Decision, kind: Kind, o: &BuildView, m: &e::Observation) -> Result<Self, Block> {
        if d.id == 0 || d.fixed_base == 0 || d.allowed_builders.is_empty()
            || !d.budget.valid() || !d.min_radius.is_finite() || !d.max_radius.is_finite()
            || d.min_radius < 0.0 || d.max_radius <= d.min_radius || d.deadline <= o.frame {
            return Err(Block::InvalidDecision);
        }
        if o.frame != m.frame { return Err(Block::Stale); }
        if !matches!(m.base, Some((tag, p)) if tag == d.fixed_base && p.valid()) {
            return Err(Block::BaseUnavailable);
        }
        Ok(Self { decision: d, kind, status: Status::Waiting, frame: o.frame,
            attempt: None, baseline: o.structures.keys().copied().collect(),
            evidence: None, transferred: None })
    }

    pub fn kind(&self) -> Kind { self.kind }
    pub fn decision(&self) -> &Decision { &self.decision }
    pub fn status(&self) -> Status { self.status }
    pub fn attempt(&self) -> Option<Attempt> { self.attempt }
    pub fn evidence(&self) -> Option<Evidence> { self.evidence }
    pub fn transferred_worker(&self) -> Option<u64> { self.transferred }
    pub(crate) fn needs_builder(&self) -> bool { self.status == Status::AwaitingStart }
    pub(crate) fn waiting(&self) -> bool { self.status == Status::Waiting }
    pub(crate) fn pause_dependency(&mut self) {
        if self.waiting() { self.status = Status::Paused(Block::DependencyUnavailable); }
    }
    pub(crate) fn cancel(&mut self) {
        if self.status != Status::Completed { self.status = Status::Cancelled; }
    }
    pub(crate) fn revoke(&mut self, worker: u64) {
        if self.transferred == Some(worker) {
            self.transferred = None;
            if self.needs_builder() { self.status = Status::Paused(Block::Unauthorized); }
        }
    }

    pub(crate) fn observe(&mut self, o: &BuildView, m: &e::Observation) {
        self.frame = o.frame;
        if self.attempt.is_none() { self.baseline.extend(o.structures.keys().copied()); }
        // Retain late evidence even after pause/cancel, never revive task.
        if let Some(a) = self.attempt {
            if self.evidence.is_none() && o.frame > a.frame {
                if let Some((&tag, _)) = o.structures.iter().find(|(tag, p)| {
                    !self.baseline.contains(*tag) && p.pos.valid()
                        && p.pos.distance2(a.site) <= 0.25_f64.powi(2)
                        && p.progress.is_finite() && p.progress > 0.0 && p.progress <= 1.0
                }) {
                    self.evidence = Some(Evidence { tag, start_frame: o.frame,
                        last_seen_frame: o.frame, ready_frame: None, power_frame: None,
                        supply_cap: o.supply_cap, accepted_frame: None,
                        attribution: Attribution::Unconfirmed });
                }
            }
            if let Some(ev) = &mut self.evidence {
                if let Some(p) = o.structures.get(&ev.tag).filter(|p| p.pos.valid()
                    && p.pos.distance2(a.site) <= 0.25_f64.powi(2)
                    && p.progress.is_finite() && p.progress > 0.0 && p.progress <= 1.0) {
                    ev.last_seen_frame = o.frame;
                    ev.supply_cap = o.supply_cap;
                    if p.progress >= 1.0 && ev.ready_frame.is_none() { ev.ready_frame = Some(o.frame); }
                    let power = match self.kind {
                        Kind::Pylon => o.power_sources.get(&ev.tag).map_or(false, |r| r.is_finite() && *r > 0.0),
                        Kind::Gateway => o.powered.contains(&ev.tag),
                    };
                    if power && ev.power_frame.is_none() { ev.power_frame = Some(o.frame); }
                    // Supply is player-wide, not proof of per-building contribution.
                    let target_cap = a.supply_cap_before.saturating_add(a.supply_provided.ceil() as u32).min(200);
                    if p.progress >= 1.0 && power && (self.kind == Kind::Gateway || o.supply_cap >= target_cap)
                        && o.frame <= self.decision.deadline
                        && matches!(self.status, Status::AwaitingStart | Status::Warping) {
                        ev.accepted_frame = Some(o.frame);
                        self.status = Status::Completed;
                    }
                }
            }
        }
        if !matches!(self.status, Status::Waiting | Status::AwaitingStart | Status::Warping) { return; }
        if let Some(ev) = self.evidence {
            if ev.last_seen_frame != o.frame {
                self.status = Status::Paused(Block::StructureLost);
            } else if o.frame >= self.decision.deadline {
                self.status = Status::Paused(Block::EffectUnconfirmed);
            } else {
                self.status = Status::Warping;
            }
        } else if self.needs_builder() && self.transferred.map_or(true, |t| !m.workers.contains_key(&t)) {
            self.status = Status::Paused(Block::BuilderLost);
        } else if !matches!(m.base, Some((tag, p)) if tag == self.decision.fixed_base && p.valid()) {
            self.status = Status::Paused(Block::BaseUnavailable);
        } else if o.frame >= self.decision.deadline {
            self.status = Status::Paused(if self.attempt.is_some() { Block::StartUnconfirmed } else { Block::Deadline });
        }
    }

    // L2: choose a member with delegated construction rights and current
    // placement evidence. L3: that Actor chooses its own local site.
    pub(crate) fn propose(&self, o: &BuildView, m: &e::Observation,
        eligible_workers: &BTreeSet<u64>) -> Result<Intent, Block> {
        if o.frame != self.frame || m.frame != self.frame { return Err(Block::Stale); }
        if !self.waiting() { return Err(Block::Inactive); }
        let (base, center) = m.base.ok_or(Block::BaseUnavailable)?;
        if base != self.decision.fixed_base { return Err(Block::BaseUnavailable); }
        let rule = o.rule.filter(|r| r.cost.valid() && r.supply_provided.is_finite()
            && r.supply_provided <= 200.0 && match self.kind {
                Kind::Pylon => r.supply_provided > 0.0,
                Kind::Gateway => r.supply_provided == 0.0,
            }).ok_or(Block::UnknownRule)?;
        if !rule.available { return Err(Block::RuleUnavailable); }
        if !rule.cost.fits(self.decision.budget) { return Err(Block::BudgetExceeded); }
        let mut candidates = Vec::new();
        let mut queried = false;
        let mut any_builder = false;
        let mut unknown_ability = false;
        let mut unavailable_ability = false;
        for &tag in self.decision.allowed_builders.intersection(eligible_workers) {
            let Some(w) = m.workers.get(&tag).filter(|w| w.pos.valid()) else { continue; };
            if !matches!(w.order, e::Order::Idle)
                && !matches!(w.order, e::Order::Gather(t) if m.patches.get(&t).map_or(false, |p|
                    p.visible_neutral_mineral && p.contents.map_or(false, |n| n > 0))) { continue; }
            let Some(builder) = o.builders.get(&tag) else { unknown_ability = true; continue; };
            if !builder.interruptible { continue; }
            match builder.ability {
                None => { unknown_ability = true; continue; }
                Some(false) => { unavailable_ability = true; continue; }
                Some(true) => {}
            }
            any_builder = true;
            let Some(sites) = o.sites.get(&tag) else { continue; };
            queried = true;
            if sites.iter().any(|s| eligible_site(&self.decision, o, center, s)) {
                candidates.push((tag, w.pos.distance2(center)));
            }
        }
        let worker = candidates.into_iter().min_by(|a,b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
            .map(|(t,_)| t).ok_or(if !any_builder {
                if unknown_ability { Block::UnknownAbility }
                else if unavailable_ability { Block::AbilityUnavailable }
                else { Block::NoEligibleBuilder }
            } else if !queried { Block::UnknownPlacement } else { Block::NoAcceptedSite })?;
        let w = m.workers[&worker];
        // L3 local selection. L4 revalidates the resulting intent.
        let site = o.sites[&worker].iter().filter(|s| eligible_site(&self.decision, o, center, s))
            .min_by(|a,b| w.pos.distance2(a.pos).total_cmp(&w.pos.distance2(b.pos))
                .then_with(|| a.pos.x.total_cmp(&b.pos.x)).then_with(|| a.pos.y.total_cmp(&b.pos.y)))
            .ok_or(Block::NoAcceptedSite)?.pos;
        Ok(Intent { task: self.decision.id, frame: o.frame, worker, site, cost: rule.cost })
    }

    pub(crate) fn validate(&self, i: Intent, o: &BuildView, m: &e::Observation,
        eligible_workers: &BTreeSet<u64>) -> Result<(), Block> {
        if i.frame != self.frame || i.task != self.decision.id
            || o.frame != self.frame || m.frame != self.frame { return Err(Block::Stale); }
        if !self.waiting() { return Err(Block::Inactive); }
        if !self.decision.allowed_builders.contains(&i.worker) || !eligible_workers.contains(&i.worker) {
            return Err(Block::Unauthorized);
        }
        let (base, center) = m.base.ok_or(Block::BaseUnavailable)?;
        if base != self.decision.fixed_base { return Err(Block::BaseUnavailable); }
        let rule = o.rule.filter(|r| r.cost.valid() && r.supply_provided.is_finite()
            && r.supply_provided <= 200.0 && match self.kind {
                Kind::Pylon => r.supply_provided > 0.0,
                Kind::Gateway => r.supply_provided == 0.0,
            }).ok_or(Block::UnknownRule)?;
        if !rule.available { return Err(Block::RuleUnavailable); }
        if rule.cost != i.cost || !i.cost.fits(self.decision.budget) { return Err(Block::BudgetExceeded); }
        let w = m.workers.get(&i.worker).filter(|w| w.pos.valid()).ok_or(Block::NoEligibleBuilder)?;
        if !o.builders.get(&i.worker).map_or(false, |b| b.interruptible && b.ability == Some(true))
            || (!matches!(w.order, e::Order::Idle)
                && !matches!(w.order, e::Order::Gather(t) if m.patches.get(&t).map_or(false, |p|
                    p.visible_neutral_mineral && p.contents.map_or(false, |n| n > 0)))) {
            return Err(Block::NoEligibleBuilder);
        }
        let sites = o.sites.get(&i.worker).ok_or(Block::UnknownPlacement)?;
        if !sites.iter().any(|s| s.pos == i.site && eligible_site(&self.decision, o, center, s)) {
            return Err(Block::NoAcceptedSite);
        }
        Ok(())
    }

    // Only Session calls this after validation, shared budget reservation
    // and exclusive L2 handoff. No SDK call here.
    pub(crate) fn admitted(&mut self, i: Intent, o: &BuildView) {
        self.baseline.extend(o.structures.keys().copied());
        self.transferred = Some(i.worker);
        self.attempt = Some(Attempt { builder: i.worker, site: i.site, frame: i.frame,
            cost: i.cost, supply_cap_before: o.supply_cap,
            supply_provided: o.rule.expect("validated rule").supply_provided, sdk_returned: None });
        self.status = Status::AwaitingStart;
    }
    pub(crate) fn record_call(&mut self, called: bool) {
        if let Some(a) = &mut self.attempt {
            a.sdk_returned = Some(called);
            if !called { self.status = Status::Paused(Block::SdkNotCalled); }
        }
    }
    pub(crate) fn clear_transfer(&mut self) { self.transferred = None; }
}
