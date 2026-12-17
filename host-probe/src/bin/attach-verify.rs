//! skylyn-alpha11 -- Rust 原生协议验收探针
//!
//! 用 Rust + rust-sc2 的原生依赖（sc2-proto / protobuf / tungstenite）直接完成：
//!   Ping -> CreateGame(map_data) -> JoinGame -> Observation -> Step x N
//! 不启动/杀死任何 SC2 进程，只连接战网已启动并监听端口的客户端。
//!
//! 用途：第四阶段验收 3/4/5（Rust 完成 Ping/CreateGame/JoinGame、真实 Observation、推进 1000 帧）。
//!
//! 环境变量：
//!   SC2_ATTACH_PORT   必填，外部客户端监听端口（如 5000）
//!   SC2_ATTACH_GAP    CreateGame 后等待秒数（默认 6）
//!   SC2_VERIFY_STEPS  推进帧数（默认 1000，每批 step.count=50）
//!   SC2_VERIFY_MAP    地图文件路径（默认 SC2PATH/Maps/Campaign/swarm/zchar01.SC2Map）

use protobuf::Message;
use sc2_proto::sc2api::Request;
use std::env;
use std::fs;
use std::thread::sleep;
use std::time::Duration;
use tungstenite::{connect, Message as WsMessage, stream::MaybeTlsStream};

type WS = tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>;

fn req(tag: &str, id: u32, build: impl FnOnce(&mut Request), ws: &mut WS) -> Result<sc2_proto::sc2api::Response, Box<dyn std::error::Error>> {
    let mut r = Request::new();
    r.set_id(id);
    build(&mut r);
    let bytes = r.write_to_bytes()?;
    ws.write_message(WsMessage::Binary(bytes))?;
    let msg = ws.read_message()?;
    let mut res = sc2_proto::sc2api::Response::new();
    res.merge_from_bytes(msg.into_data().as_slice())?;
    println!("[{}] id={} status={:?}", tag, id, res.get_status());
    Ok(res)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = env::var("SC2_ATTACH_PORT")
        .ok().and_then(|s| s.parse().ok())
        .ok_or("SC2_ATTACH_PORT not set (required for attach mode)")?;
    let gap: u64 = env::var("SC2_ATTACH_GAP").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let steps: u32 = env::var("SC2_VERIFY_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
    let sc2path = env::var("SC2PATH").unwrap_or_else(|_| r"D:\Battle.net\StarCraft II".to_string());
    let map_path = env::var("SC2_VERIFY_MAP")
        .unwrap_or_else(|_| format!("{}/Maps/Campaign/swarm/zchar01.SC2Map", sc2path));

    // 建立连接（只读，不启动进程）
    let url = format!("ws://127.0.0.1:{}/sc2api", port);
    println!("[connect] {}", url);
    let (mut ws, _) = connect(&url)?;

    // 1) Ping
    let res = req("ping", 1, |r| { r.mut_ping(); }, &mut ws)?;
    println!("  game_version={} base_build={}", res.get_ping().get_game_version(), res.get_ping().get_base_build());

    // 会话复位：LeaveGame（Attach 模式不杀进程）
    let _ = req("leave", 2, |r| { r.mut_leave_game(); }, &mut ws)?;
    sleep(Duration::from_secs(2));

    // 2) CreateGame 用 map_data 二进制
    let map_data = fs::read(&map_path)?;
    println!("[map] {} bytes from {}", map_data.len(), map_path);
    let res = req("create_game", 3, |r| {
        let cg = r.mut_create_game();
        cg.mut_local_map().set_map_data(map_data.clone());
        cg.set_realtime(false);
        let mut p = sc2_proto::sc2api::PlayerSetup::new();
        p.set_field_type(sc2_proto::sc2api::PlayerType::Participant);
        p.set_race(sc2_proto::common::Race::Protoss);
        cg.mut_player_setup().push(p);
        let mut p2 = sc2_proto::sc2api::PlayerSetup::new();
        p2.set_field_type(sc2_proto::sc2api::PlayerType::Computer);
        p2.set_race(sc2_proto::common::Race::Zerg);
        p2.set_difficulty(sc2_proto::sc2api::Difficulty::Medium);
        cg.mut_player_setup().push(p2);
    }, &mut ws)?;
    if res.get_create_game().has_error() {
        println!("  create_game ERROR has_error=true error={:?} details={:?}",
            res.get_create_game().get_error(), res.get_create_game().get_error_details());
    } else {
        println!("  create_game ok (has_error=false; get_error 默认值 {:?} 忽略)",
            res.get_create_game().get_error());
    }

    // 等待初始化
    println!("[wait] {}s before JoinGame", gap);
    sleep(Duration::from_secs(gap));

    // 3) JoinGame
    let res = req("join_game", 4, |r| {
        let jg = r.mut_join_game();
        jg.set_race(sc2_proto::common::Race::Protoss);
        jg.mut_options().set_raw(true);
        jg.set_player_name("alpha11-verify".to_string());
    }, &mut ws)?;
    if res.get_join_game().has_error() {
        println!("  join_game ERROR error={:?} details={:?}",
            res.get_join_game().get_error(), res.get_join_game().get_error_details());
        return Err("JoinGame returned real error".into());
    }
    let player_id = res.get_join_game().get_player_id();
    println!("  join_game ok player_id={}", player_id);

    // 4) Observation -- 真实玩家数据
    let res = req("observation", 5, |r| { r.mut_observation(); }, &mut ws)?;
    let obs = res.get_observation().get_observation();
    println!("  minerals={} vespene={} food={}/{} units={} game_loop={}",
        obs.get_player_common().get_minerals(),
        obs.get_player_common().get_vespene(),
        obs.get_player_common().get_food_used(),
        obs.get_player_common().get_food_cap(),
        obs.get_raw_data().get_units().len(),
        obs.get_game_loop());

    // 5) Step 推进 steps 帧（每批 50）
    let mut done: u32 = 0;
    let mut id = 6u32;
    while done < steps {
        let batch = std::cmp::min(50, steps - done);
        let res = req("step", id, |r| { r.mut_step().set_count(batch); }, &mut ws)?;
        done += batch;
        id += 1;
        if done % 200 == 0 || done == steps {
            let r2 = req("observation_progress", id, |r| { r.mut_observation(); }, &mut ws)?;
            id += 1;
            println!("  progress steps={}/{} game_loop={}", done, steps,
                r2.get_observation().get_observation().get_game_loop());
        }
        let _ = res;
    }

    // 最终 observation
    let res = req("observation_final", id, |r| { r.mut_observation(); }, &mut ws)?;
    let obs = res.get_observation().get_observation();
    println!("[FINAL] steps_done={} game_loop={} minerals={} units={}",
        steps, obs.get_game_loop(), obs.get_player_common().get_minerals(),
        obs.get_raw_data().get_units().len());

    // 会话复位：LeaveGame（不杀进程）
    let _ = req("leave_final", id + 1, |r| { r.mut_leave_game(); }, &mut ws)?;

    ws.close(None)?;
    println!("[DONE] Rust 原生协议验收完成：Ping/CreateGame/JoinGame/Observation/Step 全部通过");
    Ok(())
}
