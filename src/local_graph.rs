//! Alpha 13.2: local conservative cell evidence and endpoint coordination.
//! No SDK path accepted, collision guarantee, hidden map, or global allocator.
use crate::{combat as f,economy::Pos,operation::Decision};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_TILES:usize=2048;
pub const MAX_TILE:i32=4095;
pub type Tile=(i32,i32);

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Policy{pub task:u64,pub team:u64,pub separation:f32}
impl Policy{
    pub fn valid(&self,d:&Decision)->bool{
        self.task==d.id && self.team==d.team && self.separation.is_finite()
            && (1.0..=3.0).contains(&self.separation) && self.separation<=d.step
    }
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Snapshot{pub frame:u64,pub tiles:BTreeSet<Tile>}
impl Snapshot{
    pub fn valid(&self,d:&Decision,o:&f::Observation)->bool{
        self.frame==o.frame && self.tiles.len()<=MAX_TILES
            && self.tiles.iter().all(|&(x,y)|valid_tile((x,y)) &&
                o.actors.values().any(|a|d.in_scope(a.pos)
                    && (f64::from(x)+0.5-f64::from(a.pos.x)).abs()<=f64::from(d.step)*2.0+3.0
                    && (f64::from(y)+0.5-f64::from(a.pos.y)).abs()<=f64::from(d.step)*2.0+3.0))
    }
    pub fn edge(&self,a:Pos,b:Pos,step:f32)->bool{
        segment_tiles(a,b,step).map_or(false,|tiles|tiles.iter().all(|t|self.tiles.contains(t)))
    }
}
pub fn valid_tile(t:Tile)->bool{(0..=MAX_TILE).contains(&t.0) && (0..=MAX_TILE).contains(&t.1)}

/// Closed-cell supercover. Every unit cell touched by a bounded straight
/// segment, including cells touched only at a corner or boundary, must be
/// present. This deliberately rejects diagonal corner-cutting.
pub fn segment_tiles(a:Pos,b:Pos,step:f32)->Option<Vec<Tile>>{
    if !a.valid() || !b.valid() || !step.is_finite() || !(0.0..=6.0).contains(&step)
        || a.distance2(b)>f64::from(step).powi(2){return None;}
    let (ax,ay,bx,by)=(f64::from(a.x),f64::from(a.y),f64::from(b.x),f64::from(b.y));
    if [ax,ay,bx,by].iter().any(|&v|v<0.0 || v>f64::from(MAX_TILE)+1.0){return None;}
    let segment=|lo:f64,hi:f64,x:f64,dx:f64,t:&mut (f64,f64)|->bool{
        if dx==0.0{return x>=lo && x<=hi;}
        let v=(lo-x)/dx;let w=(hi-x)/dx;
        t.0=t.0.max(v.min(w));t.1=t.1.min(v.max(w));t.0<=t.1+1e-9
    };
    let mut out=Vec::new();
    for x in (ax.min(bx).floor() as i32-1)..=ax.max(bx).floor() as i32{
        for y in (ay.min(by).floor() as i32-1)..=ay.max(by).floor() as i32{
            let mut t=(0.0,1.0);
            if segment(f64::from(x),f64::from(x)+1.0,ax,bx-ax,&mut t)
                && segment(f64::from(y),f64::from(y)+1.0,ay,by-ay,&mut t){
                if !valid_tile((x,y)){return None;}
                out.push((x,y));
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Source{Observed,Pending,Returned}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Reservation{pub actor:u64,pub point:Pos,pub source:Source}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit{
    pub policy:Policy,pub snapshot:Snapshot,pub tick:u64,pub actors:BTreeMap<u64,Pos>,
    pub opening:Vec<Reservation>,pub closing:Vec<Reservation>,
}
pub(crate) fn endpoint_free(policy:Policy,actor:u64,point:Pos,
    peers:impl Iterator<Item=(u64,Pos)>,reservations:&[Reservation])->bool{
    let r=f64::from(policy.separation).powi(2);
    point.valid() && !peers.into_iter().any(|(tag,p)|tag!=actor && p.distance2(point)<r)
        && !reservations.iter().any(|p|p.actor!=actor && p.point.distance2(point)<r)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn p(x:f32,y:f32)->Pos{Pos{x,y}}
    #[test]
    fn supercover_diagonal_checks_both_corner_neighbors(){
        let tiles=segment_tiles(p(1.5,1.5),p(2.5,2.5),4.0).unwrap();
        assert_eq!(tiles.into_iter().collect::<BTreeSet<_>>(),BTreeSet::from([(1,1),(1,2),(2,1),(2,2)]));
        let graph=Snapshot{frame:1,tiles:BTreeSet::from([(1,1),(2,2)])};
        assert!(!graph.edge(p(1.5,1.5),p(2.5,2.5),4.0));
    }
    #[test]
    fn boundary_and_missing_middle_cells(){
        let tiles=segment_tiles(p(2.0,2.5),p(2.0,3.5),4.0).unwrap();
        assert_eq!(tiles.into_iter().collect::<BTreeSet<_>>(),BTreeSet::from([(1,2),(2,2),(1,3),(2,3)]));
        assert!(segment_tiles(p(0.0,1.0),p(1.0,1.0),4.0).is_none());
        assert!(segment_tiles(p(1.0,1.0),p(8.0,1.0),4.0).is_none());
        assert!(segment_tiles(p(f32::NAN,1.0),p(2.0,1.0),4.0).is_none());
    }
    #[test]
    fn reservation_is_advisory_and_actor_specific(){
        let policy=Policy{task:10,team:6,separation:2.0};
        let reservations=[Reservation{actor:40,point:p(5.0,5.0),source:Source::Returned}];
        assert!(!endpoint_free(policy,41,p(5.0,5.0),std::iter::empty(),&reservations));
        assert!(endpoint_free(policy,40,p(5.0,5.0),std::iter::empty(),&reservations));
        assert!(!endpoint_free(policy,41,p(6.0,5.0),[(42,p(7.0,5.0))].into_iter(),&[]));
        assert!(endpoint_free(policy,41,p(7.0,5.0),std::iter::empty(),&reservations));
    }
}
