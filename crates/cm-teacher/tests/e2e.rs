use cm_core::config::{StudentConfig, TeacherConfig};
use cm_core::protocol::ScreenMode;
use cm_core::version::APP_VERSION;
use cm_student::client::{ClientEvent, StudentClient};
use cm_student::router::{CommandRouter, RouterEvent};
use cm_teacher::mcp_server::ClassroomMCPServer;
use cm_teacher::server::TeacherServer;
use serde_json::{json, Value};
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::tempdir;

fn make_teacher(dir: &std::path::Path, room: &str, secret: &str) -> Arc<TeacherServer> {
    let mut cfg = TeacherConfig::default();
    cfg.initialized = true;
    cfg.bind_host = "127.0.0.1".to_string();
    cfg.tcp_port = 0;
    cfg.discovery_enabled = false;
    cfg.classroom_id = room.to_string();
    cfg.class_secret = secret.to_string();
    cfg.thumb_fps = 0.0; // avoid GDI capture churn during unit/integration tests
    cfg.ensure_classrooms();
    TeacherServer::new(cfg, dir.join("config.json"), dir.to_path_buf())
}

async fn wait_for_students(srv: &TeacherServer, count: usize, timeout: Duration) -> Vec<String> {
    let deadline = Instant::now() + timeout;
    loop {
        let snaps = srv.list_snapshots(None).await;
        let ids: Vec<String> = snaps
            .into_iter()
            .filter(|s| s.online)
            .map(|s| s.client_id)
            .collect();
        if ids.len() >= count {
            return ids;
        }
        assert!(
            Instant::now() < deadline,
            "Timed out waiting for {count} student(s), got {}",
            ids.len()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn full_tls_e2e_multi_teacher_commands_files_demo_and_mcp() {
    let root = tempdir().unwrap();
    let t1_dir = root.path().join("t1");
    let t2_dir = root.path().join("t2");
    let st_dir = root.path().join("st");
    let st_wrong_dir = root.path().join("st_wrong");
    fs::create_dir_all(&t1_dir).unwrap();
    fs::create_dir_all(&t2_dir).unwrap();
    fs::create_dir_all(&st_dir).unwrap();
    fs::create_dir_all(&st_wrong_dir).unwrap();

    let t1 = make_teacher(&t1_dir, "LAB-E2E", "SECRET-KEY-99");
    let t2 = make_teacher(&t2_dir, "LAB-E2E", "SECRET-KEY-99");
    t1.start().await.unwrap();
    t2.start().await.unwrap();
    let p1 = t1.bound_port();
    let p2 = t2.bound_port();
    assert!(p1 > 0 && p2 > 0);

    let router_events: Arc<Mutex<Vec<RouterEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let re_cb = router_events.clone();
    let router = CommandRouter::new(move |ev| {
        re_cb.lock().unwrap().push(ev);
    });

    let client_events: Arc<Mutex<Vec<ClientEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let ce_cb = client_events.clone();
    let mut scfg = StudentConfig::default();
    scfg.initialized = true;
    scfg.classroom_id = "LAB-E2E".to_string();
    scfg.class_secret = "SECRET-KEY-99".to_string();
    scfg.discovery_enabled = false;
    scfg.manual_host = format!("127.0.0.1:{p1}, 127.0.0.1:{p2}");
    scfg.display_name = "TEST-PC1".to_string();

    let student = Arc::new(StudentClient::new(
        scfg,
        st_dir.join("config.json"),
        router,
        move |ev| ce_cb.lock().unwrap().push(ev),
    ));
    let _st_task = student.start();

    // 1. Both teachers receive the student simultaneously!
    let cid1 = wait_for_students(&t1, 1, Duration::from_secs(8)).await[0].clone();
    let cid2 = wait_for_students(&t2, 1, Duration::from_secs(8)).await[0].clone();
    assert_eq!(cid1, cid2);

    // 2. Wrong PSK client must be rejected
    let mut bad_cfg = StudentConfig::default();
    bad_cfg.initialized = true;
    bad_cfg.classroom_id = "LAB-E2E".to_string();
    bad_cfg.class_secret = "WRONG-PSK".to_string();
    bad_cfg.discovery_enabled = false;
    bad_cfg.manual_host = format!("127.0.0.1:{p1}");
    let bad_student = Arc::new(StudentClient::new(
        bad_cfg,
        st_wrong_dir.join("config.json"),
        CommandRouter::new(|_| {}),
        |_| {},
    ));
    let _bad_task = bad_student.start();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        t1.list_snapshots(None)
            .await
            .into_iter()
            .filter(|s| s.online)
            .count(),
        1
    );
    bad_student.stop();

    // 3. PING regression test: updating runtime state (last_ping_ms) MUST NOT break subsequent commands!
    let ping_res = t1.ping_client(&cid1).await;
    assert_eq!(ping_res["ok"], true);
    assert!(ping_res["data"]["rtt_ms"].as_f64().is_some());

    // 4. GET_SYSTEM_INFO verifies app_version == "4.0.0"
    let sys_res = t1.send_command(&cid1, "GET_SYSTEM_INFO", json!({}), 10.0).await;
    assert_eq!(sys_res["ok"], true);
    assert_eq!(sys_res["data"]["app_version"], APP_VERSION);

    // 5. Cyrillic UTF-8 PowerShell
    let ps_res = t1
        .send_command(
            &cid1,
            "POWERSHELL",
            json!({ "script": "Write-Output 'Привет Мир 4.0'", "timeout": 15 }),
            20.0,
        )
        .await;
    assert_eq!(ps_res["ok"], true);
    let stdout = ps_res["data"]["stdout"].as_str().unwrap_or("");
    assert!(stdout.contains("Привет Мир 4.0"), "Unexpected stdout: {stdout}");

    // 6. Custom LOCK_SCREEN + UNLOCK_SCREEN
    let lk = t1
        .lock_screen(&cid1, Some("ТЕСТ БАН"), Some("причина: тест"), Some("#0A84FF"))
        .await;
    assert_eq!(lk["ok"], true);
    assert!(t1.list_snapshots(None).await[0].locked);
    let unlk = t1.unlock_screen(&cid1).await;
    assert_eq!(unlk["ok"], true);
    assert!(!t1.list_snapshots(None).await[0].locked);

    // 7. POWER_ACTION countdown dispatches event instead of shutting down test PC
    let pw = t1.power_action(&cid1, "reboot", Some(25)).await;
    assert_eq!(pw["ok"], true);
    assert!(router_events.lock().unwrap().iter().any(|e| matches!(
        e,
        RouterEvent::PowerCountdown { action, delay } if action == "reboot" && *delay == 25
    )));

    // 8. Chunked file transfer with SHA-256 verification
    let src_file = root.path().join("lesson.txt");
    let dest_dir = root.path().join("recv");
    fs::create_dir_all(&dest_dir).unwrap();
    let big_content: Vec<u8> = "Урок 4.0 Rust + Liquid Glass!\n".repeat(4000).into_bytes();
    fs::write(&src_file, &big_content).unwrap();
    let ft = t1
        .send_file(&cid1, &src_file, dest_dir.to_str().unwrap(), true, false)
        .await;
    assert_eq!(ft["ok"], true, "File transfer failed: {ft}");
    let recv_path = dest_dir.join("lesson.txt");
    assert_eq!(fs::read(&recv_path).unwrap(), big_content);

    // 9. Selective Demo Broadcast (start targeted -> stop)
    t1.start_demo_broadcast(Some(10.0), Some(640), Some(60), Some(false), Some("Демо".into()), Some(1), Some(vec![cid1.clone()])).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert!(t1.is_demo_active().await);
    assert!(client_events.lock().unwrap().iter().any(|e| matches!(
        e,
        ClientEvent::DemoControl { active: true, .. }
    )));
    t1.stop_demo_broadcast().await;
    assert!(!t1.is_demo_active().await);

    // 10. ScreenControl command succeeds & updates session runtime
    assert!(t1.set_screen_mode(&cid1, ScreenMode::Live, 30.0, 1280, 75, 1, true).await);
    assert!(t1.set_screen_mode(&cid1, ScreenMode::Off, 0.0, 480, 72, 1, false).await);

    // 11. Legacy known_students without inner client_id falls back to map key
    {
        let mut c = t1.config.write().await;
        c.known_students.insert(
            "LEGACY-PC-99".to_string(),
            cm_core::config::KnownStudent {
                client_id: String::new(),
                hostname: "LEGACY".to_string(),
                display_name: "ПК-99".to_string(),
                username: "User".to_string(),
                ip: "192.168.0.99".to_string(),
                os_info: "Windows 11".to_string(),
                classroom_id: "LAB-E2E".to_string(),
                app_version: "3.5.5".to_string(),
            },
        );
    }
    let snaps_all = t1.list_snapshots(None).await;
    assert!(snaps_all.iter().any(|s| !s.online && s.client_id == "LEGACY-PC-99" && s.label == "ПК-99"));

    // 12. MCP Server HTTP JSON-RPC (401 + initialize + tools/list + tools/call)
    let mcp = ClassroomMCPServer::new(t1.clone(), 0, "tok_secret_123".to_string(), |_| {});
    let mcp_port = mcp.start().await.unwrap();
    let mcp_url = format!("http://127.0.0.1:{mcp_port}/mcp");
    let http = ureq::AgentBuilder::new().timeout(Duration::from_secs(5)).build();

    let unauth = http
        .post(&mcp_url)
        .send_json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
    assert!(matches!(unauth, Err(ureq::Error::Status(401, _))));

    let init_r: Value = http
        .post(&mcp_url)
        .set("Authorization", "Bearer tok_secret_123")
        .send_json(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(init_r["result"]["serverInfo"]["version"], APP_VERSION);

    let list_r: Value = http
        .post(&mcp_url)
        .set("Authorization", "Bearer tok_secret_123")
        .send_json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .unwrap()
        .into_json()
        .unwrap();
    assert_eq!(list_r["result"]["tools"].as_array().unwrap().len(), 10);

    let call_r: Value = http
        .post(&mcp_url)
        .set("Authorization", "Bearer tok_secret_123")
        .send_json(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "list_students", "arguments": {} }
        }))
        .unwrap()
        .into_json()
        .unwrap();
    let txt = call_r["result"]["content"][0]["text"].as_str().unwrap();
    assert!(txt.contains("TEST-PC1"));

    mcp.stop();
    student.stop();
    t1.stop().await;
    t2.stop().await;
}
