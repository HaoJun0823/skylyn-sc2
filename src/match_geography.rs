//! RC8 L0 public geography and fog-bounded intelligence. No host handles,
//! command authority, enemy income estimates or executable historical tags.
use crate::match_ai::*;
use crate::match_campaign::Control;
use std::cmp::Reverse;
use std::collections::{BTreeMap,BTreeSet,BinaryHeap,VecDeque};
use std::sync::Arc;

#[derive(Clone,Copy,Debug,Default)]
pub struct Tile {pub walk:Option<bool>,pub height:Option<u8>}
#[derive(Clone,Debug,Default)]
pub struct Atlas {pub x0:u32,pub y0:u32,pub width:u32,pub height:u32,tiles:Vec<Tile>,clearance:Vec<u8>}
impl Atlas {
    pub fn new(x0:u32,y0:u32,width:u32,height:u32,tiles:Vec<Tile>)->Self{
        if width==0||height==0||width>512||height>512||tiles.len()!=width as usize*height as usize{return Self::default();}
        let mut a=Self{x0,y0,width,height,clearance:vec![8;tiles.len()],tiles};
        // Bounded Manhattan distance to public blocked/unknown cells; a
        // narrow-lane proxy, not a collision-radius or unit formation proof.
        let mut queue=VecDeque::new();
        for i in 0..a.tiles.len(){
            let x=i%width as usize;let y=i/width as usize;
            if a.tiles[i].walk!=Some(true){a.clearance[i]=0;queue.push_back(i);}
            else if x==0||y==0||x+1==width as usize||y+1==height as usize{a.clearance[i]=1;queue.push_back(i);}
        }
        while let Some(i)=queue.pop_front(){
            let v=a.clearance[i].saturating_add(1).min(8);
            for j in a.neighbors(i).into_iter().flatten(){
                if a.clearance[j]>v{a.clearance[j]=v;queue.push_back(j);}
            }
        }
        a
    }
    pub fn known(&self)->bool{!self.tiles.is_empty()}
    pub fn tiles(&self)->usize{self.tiles.len()}
    fn index(&self,p:Pos)->Option<usize>{
        if !self.known()||!p.valid()||p.x<self.x0 as f32||p.y<self.y0 as f32{return None;}
        let x=(p.x-self.x0 as f32).floor() as u32;let y=(p.y-self.y0 as f32).floor() as u32;
        if x>=self.width||y>=self.height{return None;}
        Some((y*self.width+x) as usize)
    }
    fn pos(&self,i:usize)->Pos{Pos{x:self.x0 as f32+(i%self.width as usize) as f32+0.5,
        y:self.y0 as f32+(i/self.width as usize) as f32+0.5}}
    fn neighbors(&self,i:usize)->[Option<usize>;4]{
        let w=self.width as usize;let x=i%w;let y=i/w;
        [if x>0{Some(i-1)}else{None},if x+1<w{Some(i+1)}else{None},
         if y>0{Some(i-w)}else{None},if y+1<self.height as usize{Some(i+w)}else{None}]
    }
    fn snap(&self,p:Pos)->Option<usize>{
        let i=self.index(p)?;
        if self.tiles[i].walk==Some(true){return Some(i);}
        let x=(i%self.width as usize) as i32;let y=(i/self.width as usize) as i32;
        let mut best=None;
        for dy in -4i32..=4{for dx in -4i32..=4{
            if x+dx<0||y+dy<0||x+dx>=self.width as i32||y+dy>=self.height as i32{continue;}
            let j=((y+dy)*self.width as i32+x+dx) as usize;
            if self.tiles[j].walk!=Some(true){continue;}
            let d=(dx*dx+dy*dy,j);
            if best.map_or(true,|old:(i32,usize)|d<old){best=Some(d);}
        }}
        best.map(|(_,j)|j)
    }
    pub fn height_at(&self,p:Pos)->Option<u8>{self.index(p).and_then(|i|self.tiles[i].height)}
    pub fn walk_at(&self,p:Pos)->Option<bool>{self.index(p).and_then(|i|self.tiles[i].walk)}
    pub fn clearance_at(&self,p:Pos)->Option<u8>{let i=self.index(p)?;self.tiles[i].walk.map(|_|self.clearance[i])}
    pub fn relative_height(&self,at:Pos,other:Pos)->Option<i16>{Some(self.height_at(at)? as i16-self.height_at(other)? as i16)}
    fn cost(&self,i:usize,j:usize)->u32{
        let narrow=match self.clearance[i].min(self.clearance[j]){0|1=>6,2=>3,_=>0};
        let slope=self.tiles[i].height.zip(self.tiles[j].height).map_or(0,|(a,b)|((a as i16-b as i16).unsigned_abs() as u32/6).min(5));
        10+narrow+slope
    }
}
#[derive(Debug)]
pub struct Field {atlas:Arc<Atlas>,seeds:Vec<usize>,cost:Vec<u32>,next:Vec<usize>}
impl Field{
    pub fn new(atlas:Arc<Atlas>,points:&[Pos])->Option<Self>{
        if !atlas.known()||atlas.tiles.iter().any(|t|t.walk.is_none()){return None;}
        let mut seeds:Vec<_>=points.iter().filter_map(|p|atlas.snap(*p)).collect();
        seeds.sort_unstable();seeds.dedup();if seeds.is_empty(){return None;}
        let mut f=Self{cost:vec![u32::MAX;atlas.tiles.len()],next:vec![usize::MAX;atlas.tiles.len()],atlas,seeds};
        let mut heap=BinaryHeap::new();
        for &i in &f.seeds{f.cost[i]=0;f.next[i]=i;heap.push(Reverse((0u32,i)));}
        while let Some(Reverse((d,i)))=heap.pop(){
            if d!=f.cost[i]{continue;}
            for j in f.atlas.neighbors(i).into_iter().flatten(){
                if f.atlas.tiles[j].walk!=Some(true){continue;}
                let n=d.saturating_add(f.atlas.cost(i,j));
                if n<f.cost[j]{f.cost[j]=n;f.next[j]=i;heap.push(Reverse((n,j)));}
            }
        }
        Some(f)
    }
    pub fn matches(&self,atlas:&Arc<Atlas>,points:&[Pos])->bool{
        if !Arc::ptr_eq(atlas,&self.atlas){return false;}
        let mut s:Vec<_>=points.iter().filter_map(|p|atlas.snap(*p)).collect();s.sort_unstable();s.dedup();s==self.seeds
    }
    // Outer None means no public endpoint available; Some(None) means
    // disconnected in the static grid, not proof of permanent inaccessibility.
    pub fn cost_at(&self,p:Pos)->Option<Option<u32>>{
        let i=self.atlas.snap(p)?;Some((self.cost[i]!=u32::MAX).then_some(self.cost[i]))
    }
    pub fn path(&self,from:Pos,limit:usize)->Option<Vec<Pos>>{
        let mut i=self.atlas.snap(from)?;
        if self.cost[i]==u32::MAX{return None;}
        let mut out=vec![self.atlas.pos(i)];
        for _ in 0..limit.min(128){
            let next=self.next[i];if next==i{break;}if next>=self.next.len()||self.cost[next]>=self.cost[i]{return None;}
            i=next;out.push(self.atlas.pos(i));
        }
        Some(out)
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum RouteStatus{#[default] Unknown,Ground,Disconnected,AirOnly}
#[derive(Clone,Copy,Debug,Default)]
pub struct Approach {pub status:RouteStatus,pub target:Option<Pos>,pub origin:Option<Pos>,pub waypoint:Option<Pos>,pub staging:Option<Pos>,
    pub cost:Option<u32>,pub narrow:u32,pub uphill:u32,pub hold:bool,
    pub detour:bool,pub direct_risk:u32,pub selected_risk:u32,pub searched:u32}
#[derive(Default)]
pub struct Geography {base:Option<Field>,target:Option<Field>}
impl Geography{
    pub fn update_bases(&mut self,w:&World){
        let mut bases:Vec<_>=w.own.values().filter(|a|a.ready&&a.kind==Kind::Nexus).map(|a|a.pos).collect();
        if bases.is_empty(){bases.push(w.home);}
        if !self.base.as_ref().map_or(false,|f|f.matches(&w.terrain,&bases)){self.base=Field::new(Arc::clone(&w.terrain),&bases);}
    }
    pub fn access(&self,p:Pos)->Option<Option<u32>>{self.base.as_ref()?.cost_at(p)}
    pub fn approach(&mut self,w:&World,target:Pos)->Approach{
        self.approach_control(w,target,&Control::default())
    }
    pub fn approach_control(&mut self,w:&World,target:Pos,control:&Control)->Approach{
        self.approach_cohort(w,target,control,&BTreeSet::new())
    }
    pub fn approach_cohort(&mut self,w:&World,target:Pos,control:&Control,delegated:&BTreeSet<Tag>)->Approach{
        let mut a=Approach{target:Some(target),..Approach::default()};
        // L2's prior delegation is feedback, not a command. Re-intersect
        // its tags with the CURRENT owned ready roster. New armies fall back
        // to the actual observation until L2 forms a cohort.
        let all:Vec<_>=w.own.iter().filter(|(_,u)|u.ready&&u.kind.fighter()).collect();
        let known:Vec<_>=all.iter().copied().filter(|(t,_)|delegated.contains(*t)).collect();
        let cohort=if known.len()>=2||(known.len()==1&&all.len()==1){known}else{all};
        let ground:Vec<_>=cohort.iter().filter(|(_,u)|!u.detail.flying).map(|(_,u)|*u).collect();
        if ground.is_empty(){if cohort.iter().any(|(_,u)|u.detail.flying){a.status=RouteStatus::AirOnly;}return a;}
        if !w.terrain.known(){return a;}
        // Representative actual ground-cohort position, not a fictional
        // centroid in a cliff. Favor density first, then objective progress.
        let front=ground.iter().copied().max_by(|x,y|{
            let n=|u:&Own|ground.iter().filter(|v|u.pos.dist(v.pos)<10.0).count();
            n(x).cmp(&n(y)).then_with(||y.pos.dist(target).total_cmp(&x.pos.dist(target)))
        }).unwrap().pos;
        a.origin=Some(front);
        // Reuse a moving contact's target field only when the new endpoint
        // is on the same atlas and costs at most a short connected walk from
        // the old endpoint; Euclidean proximity across a wall is not enough.
        let reuse=self.target.as_ref().map_or(false,|f|f.matches(&w.terrain,&[target])||
            Arc::ptr_eq(&f.atlas,&w.terrain)&&f.cost_at(target).flatten().map_or(false,|c|c<=36));
        if !reuse{self.target=Field::new(Arc::clone(&w.terrain),&[target]);}
        let Some(field)=&self.target else{return a;};
        match field.cost_at(front){None=>return a,Some(None)=>{a.status=RouteStatus::Disconnected;a.staging=Some(front);return a;},Some(Some(c))=>a.cost=Some(c)}
        let Some(direct)=field.path(front,28)else{a.cost=None;return a;};
        a.direct_risk=control.path_risk(&direct,false);a.selected_risk=a.direct_risk;
        let mut chosen=direct;
        if a.direct_risk>=40&&chosen.len()>6{
            let (alternative,searched)=detour(&w.terrain,control,&chosen);
            a.searched=searched;
            if let Some(path)=alternative{
                let risk=control.path_risk(&path,false);
                if risk.saturating_mul(5)<=a.direct_risk.saturating_mul(4)&&risk.saturating_add(12)<a.direct_risk{
                    a.detour=true;a.selected_risk=risk;chosen=path;
                }
            }
        }
        let path:Vec<_>=chosen.into_iter().take(21).collect();
        a.status=RouteStatus::Ground;
        a.narrow=path.iter().filter(|&&q|w.terrain.clearance_at(q).map_or(false,|v|v<=2)).count() as u32;
        a.uphill=path.windows(2).filter(|q|w.terrain.relative_height(q[1],q[0]).map_or(false,|v|v>=3)).count() as u32;
        // A shorter detour waypoint reduces the chance that native movement
        // cuts across the risk corridor. It is still not a path guarantee.
        let lead=if a.detour{path.get(6).or_else(||path.last()).copied().unwrap_or(target)}
            else{path.get(12).copied().unwrap_or(target)};
        a.waypoint=Some(lead);
        // Only CURRENT visible armed opponents can justify holding a front.
        // Static choke/height alone does not authorize an endless avoidance.
        let defenders:Vec<_>=w.enemies.values().filter(|e|e.detail.armed&&!e.detail.flying&&
            path.iter().any(|q|q.dist(e.pos)<8.0)).collect();
        let nearby=ground.iter().filter(|u|u.pos.dist(front)<10.0).count();
        let high=defenders.iter().any(|e|w.terrain.relative_height(e.pos,front).map_or(false,|h|h>=6));
        a.hold=(a.narrow>=3||high)&&defenders.len()>=3&&defenders.len()*2>=nearby&&
            (!a.detour||control.path_risk(&path,false)>=40);
        if a.hold{a.staging=Some(front);}
        a
    }
}
// Bounded local A*: same reachable endpoints as the public static route.
// The route is a preference, not a proof of current collision-free movement.
// No global recomputation per enemy; cap popped nodes and path length.
fn detour(atlas:&Atlas,control:&Control,direct:&[Pos])->(Option<Vec<Pos>>,u32){
    let Some(start)=direct.first().and_then(|p|atlas.index(*p))else{return (None,0);};
    let Some(end)=direct.last().and_then(|p|atlas.index(*p))else{return (None,0);};
    if start==end{return (None,0);}
    let origin=atlas.pos(start);let target=atlas.pos(end);
    let heuristic=|i:usize|{let q=atlas.pos(i);((q.x-target.x).abs()+(q.y-target.y).abs()) as u32*10};
    let mut costs:BTreeMap<usize,u32>=BTreeMap::new();
    let mut prev:BTreeMap<usize,usize>=BTreeMap::new();
    let mut heap=BinaryHeap::new();
    costs.insert(start,0);heap.push(Reverse((heuristic(start),0u32,start)));
    let mut searched=0u32;
    while let Some(Reverse((_,g,i)))=heap.pop(){
        if costs.get(&i).copied()!=Some(g){continue;}
        if searched>=1800{break;}searched+=1;
        if i==end{
            let mut p=vec![atlas.pos(i)];let mut j=i;
            while j!=start{
                let Some(&parent)=prev.get(&j)else{return (None,searched);};
                j=parent;p.push(atlas.pos(j));
                if p.len()>direct.len().saturating_mul(2).saturating_add(4).min(64){return (None,searched);}
            }
            p.reverse();return (Some(p),searched);
        }
        for j in atlas.neighbors(i).into_iter().flatten(){
            let q=atlas.pos(j);
            if atlas.tiles[j].walk!=Some(true)||q.dist(origin)>32.0{continue;}
            let penalty=(control.risk(q,false)/2).min(100);
            let n=g.saturating_add(atlas.cost(i,j)).saturating_add(penalty);
            if costs.get(&j).map_or(true,|&old|n<old){
                costs.insert(j,n);prev.insert(j,i);heap.push(Reverse((n.saturating_add(heuristic(j)),n,j)));
            }
        }
    }
    (None,searched)
}
/// Positional preference only. Public height does NOT predict line of sight
/// or damage; current host attackability and range still own firing legality.
pub fn position_advantage(w:&World,a:&Own,q:Pos)->f32{
    if a.detail.flying||!w.terrain.known(){return 0.0;}
    let mut high=0f32;let mut n=0;
    for e in w.enemies.values().filter(|e|e.detail.armed&&!e.detail.flying&&e.pos.dist(q)<14.0){
        if let Some(d)=w.terrain.relative_height(q,e.pos){high+=(d as f32/8.0).clamp(-2.0,2.0);n+=1;}
    }
    let slope=if n==0{0.0}else{high/n as f32};
    let room=w.terrain.clearance_at(q).map_or(0.0,|v|v.min(4) as f32*0.12);
    slope+room
}
pub fn defense_position(w:&World,base:Pos)->Pos{
    if !w.terrain.known(){return base;}
    let contacts:Vec<_>=w.enemies.values().filter(|e|e.detail.armed&&!e.detail.flying&&e.pos.dist(base)<22.0).collect();
    if contacts.is_empty(){return base;}
    let score=|q:Pos|{
        let pressure=contacts.iter().map(|e|(e.detail.ground_range.max(2.0)+1.0-e.pos.dist(q)).max(0.0)).sum::<f32>();
        let higher=contacts.iter().map(|e|w.terrain.relative_height(q,e.pos).map_or(0.0,|d|(d as f32/8.0).clamp(-2.0,2.0))).sum::<f32>()/contacts.len() as f32;
        let nearest=contacts.iter().map(|e|q.dist(e.pos)).fold(30.0f32,f32::min);
        higher*3.0-pressure*1.5-(nearest-8.0).abs()*0.35-q.dist(base)*0.15
    };
    let mut best=(score(base),base);
    for radius in [3.0f32,6.0]{for i in 0..12{
        let theta=i as f32*std::f32::consts::TAU/12.0;
        let q=Pos{x:base.x+radius*theta.cos(),y:base.y+radius*theta.sin()};
        if w.terrain.walk_at(q)!=Some(true){continue;}
        // Never place a defense anchor on the far side of a known wall/plateau.
        if (1..=6).any(|j|{let t=j as f32/6.0;let s=Pos{x:base.x+(q.x-base.x)*t,y:base.y+(q.y-base.y)*t};
            j>2&&w.terrain.walk_at(s)!=Some(true)}){continue;}
        let v=score(q);
        if v>best.0+0.1{best=(v,q);}
    }}
    best.1
}
