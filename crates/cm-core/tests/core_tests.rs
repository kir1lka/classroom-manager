use cm_core::config::{load_config, natural_sort_key, save_config, StudentConfig, TeacherConfig};
use cm_core::protocol::{
    decode_discovery_packet, encode_discovery_packet, pack_file_chunk, pack_screen_frame,
    read_frame, send_json, send_raw, unpack_file_chunk, unpack_screen_frame, MessageType,
    ScreenMode, MAX_FRAME_SIZE,
};
use cm_core::security::{
    compute_discovery_tag, compute_session_hmac, hash_password, verify_password,
    verify_session_hmac,
};
use cm_core::updater::{
    atomic_replace_executable, check_release_from_url, download_file_to, is_newer_version,
    parse_version, verify_pe_executable,
};
use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use tempfile::tempdir;

#[test]
fn scrypt_hash_verify_roundtrip_and_wrong_password() {
    let h = hash_password("SuperSecret123!").expect("hash");
    assert!(h.starts_with("scrypt$"));
    let parts: Vec<&str> = h.split('$').collect();
    assert_eq!(parts.len(), 3);
    assert!(verify_password("SuperSecret123!", &h));
    assert!(!verify_password("wrong", &h));
    assert!(!verify_password("", &h));
    assert!(!verify_password("SuperSecret123!", "invalid$format"));
}

#[test]
fn hmac_session_and_discovery_tag() {
    let tag1 = compute_discovery_tag("LAB-101", "KEY-1234");
    let tag2 = compute_discovery_tag(" lab-101 ", "KEY-1234");
    assert_eq!(tag1.len(), 16);
    assert_eq!(tag1, tag2);
    assert_ne!(tag1, compute_discovery_tag("LAB-102", "KEY-1234"));

    let mac = compute_session_hmac("KEY-1234", "LAB-101", "nonce_abc");
    assert!(verify_session_hmac("KEY-1234", "lab-101", "nonce_abc", &mac));
    assert!(!verify_session_hmac("WRONG-KEY", "LAB-101", "nonce_abc", &mac));
    assert!(!verify_session_hmac("KEY-1234", "LAB-101", "other_nonce", &mac));
}

#[tokio::test]
async fn protocol_framing_screen_file_and_oversize_reject() {
    let (mut client, mut server) = tokio::io::duplex(64 * 1024);
    let payload = json!({ "hello": "привет", "num": 42 });
    send_json(&mut client, MessageType::CmdRequest, &payload)
        .await
        .unwrap();
    let (mt, data) = read_frame(&mut server).await.unwrap();
    assert_eq!(mt, MessageType::CmdRequest);
    let parsed: serde_json::Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(parsed, payload);

    // Screen frame pack/unpack
    let jpeg = b"\xff\xd8\xff\xe0FAKEJPEG\xff\xd9";
    let packed = pack_screen_frame(1920, 1080, ScreenMode::Live, jpeg);
    send_raw(&mut client, MessageType::ScreenFrame, &packed)
        .await
        .unwrap();
    let (mt2, raw2) = read_frame(&mut server).await.unwrap();
    assert_eq!(mt2, MessageType::ScreenFrame);
    let (w, h, mode, body) = unpack_screen_frame(&raw2).unwrap();
    assert_eq!((w, h, mode), (1920, 1080, ScreenMode::Live));
    assert_eq!(body, jpeg);

    // File chunk pack/unpack
    let tid = "0123456789abcdef0123456789abcdef";
    let fchunk = pack_file_chunk(tid, b"chunk-bytes").unwrap();
    let (rtid, rdata) = unpack_file_chunk(&fchunk).unwrap();
    assert_eq!(rtid, tid);
    assert_eq!(rdata, b"chunk-bytes");

    // Discovery UDP packet
    let pkt = encode_discovery_packet(&json!({ "type": "DISCOVER", "tag": "deadbeef" }));
    let dec = decode_discovery_packet(&pkt).unwrap();
    assert_eq!(dec["type"], "DISCOVER");
    assert_eq!(dec["tag"], "deadbeef");
    assert!(decode_discovery_packet(b"BADMAGC{}").is_none());

    // Oversize frame rejection
    let mut header = Vec::new();
    header.extend_from_slice(&((MAX_FRAME_SIZE as u32) + 100).to_be_bytes());
    header.push(MessageType::Heartbeat as u8);
    tokio::io::AsyncWriteExt::write_all(&mut client, &header)
        .await
        .unwrap();
    assert!(read_frame(&mut server).await.is_err());
}

#[test]
fn config_legacy_bom_backup_recovery_and_rooms() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.json");

    // Legacy v3.5.5 JSON with UTF-8 BOM, string ports, comma decimal FPS, extra unknown field
    let legacy = "\u{feff}{\"initialized\":true,\"classroom_id\":\"VR-1\",\"class_secret\":\"ABCD\",\"tcp_port\":\"45459\",\"live_fps\":\"59,5\",\"unknown_v3_field\":123}";
    fs::write(&path, legacy.as_bytes()).unwrap();
    let mut cfg: TeacherConfig = load_config(&path);
    assert!(cfg.initialized);
    assert_eq!(cfg.tcp_port, 45459);
    assert!((cfg.live_fps - 59.5).abs() < 0.01);

    // Multi-room ops
    cfg.add_or_update_classroom("VR-2", "EFGH");
    assert_eq!(cfg.classrooms.len(), 2);
    assert!(cfg.set_active_classroom("vr-2"));
    assert_eq!(cfg.classroom_id, "VR-2");
    assert!(cfg.remove_classroom("VR-1"));
    assert!(!cfg.remove_classroom("VR-2")); // Cannot delete last room

    // Atomic save creates .bak on overwrite; corrupt main file recovers from .bak
    save_config(&path, &cfg).unwrap();
    save_config(&path, &cfg).unwrap();
    fs::write(&path, "{broken json").unwrap();
    let recovered: TeacherConfig = load_config(&path);
    assert_eq!(recovered.classroom_id, "VR-2");

    // Student default load
    let st: StudentConfig = load_config(&dir.path().join("missing_student.json"));
    assert!(!st.initialized);

    // Natural sort key: PC1, PC2, PC10
    let mut names = vec!["PC10", "PC2", "PC1", "PC20", "PC3"];
    names.sort_by_key(|s| natural_sort_key(s));
    assert_eq!(names, vec!["PC1", "PC2", "PC3", "PC10", "PC20"]);
}

#[test]
fn updater_version_compare_and_atomic_replace_mock_http() {
    assert_eq!(parse_version("v4.1.2"), (4, 1, 2));
    assert!(is_newer_version("4.0.1", "4.0.0"));
    assert!(!is_newer_version("3.5.5", "4.0.0"));

    let dir = tempdir().unwrap();
    let fake_pe_len = 70_000usize;
    let mut fake_pe = vec![0u8; fake_pe_len];
    fake_pe[0] = b'M';
    fake_pe[1] = b'Z';

    // Serve mock GitHub Release JSON and binary over localhost TCP
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let pe_clone = fake_pe.clone();
    let srv = thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut stream, _)) = listener.accept() else { break };
            let mut req_buf = [0u8; 2048];
            let n = stream.read(&mut req_buf).unwrap_or(0);
            let req_line = String::from_utf8_lossy(&req_buf[..n]);
            if req_line.contains("/bin") {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    pe_clone.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&pe_clone);
            } else {
                let body = format!(
                    r#"{{"tag_name":"v4.9.9","body":"Test release","html_url":"https://example.com","assets":[{{"name":"ClassroomTeacher.exe","browser_download_url":"http://127.0.0.1:{port}/bin"}}]}}"#
                );
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        }
    });

    let check = check_release_from_url(&format!("http://127.0.0.1:{port}/latest"), "4.0.0");
    assert!(check.has_update);
    let dl_url = check
        .release
        .unwrap()
        .assets
        .get("ClassroomTeacher.exe")
        .unwrap()
        .clone();

    let staged = dir.path().join("staged.exe");
    let mut seen_bytes = 0u64;
    download_file_to(&dl_url, &staged, |got, _| seen_bytes = got).unwrap();
    assert_eq!(seen_bytes, fake_pe_len as u64);
    assert_eq!(verify_pe_executable(&staged, 50_000).unwrap(), fake_pe_len as u64);

    // Non-PE rejection
    let bad = dir.path().join("bad.exe");
    fs::write(&bad, vec![b'N'; 60_000]).unwrap();
    assert!(verify_pe_executable(&bad, 50_000).is_err());

    // Atomic replacement creates .old and moves staged binary into target
    let target = dir.path().join("ClassroomTeacher.exe");
    fs::write(&target, b"OLD_BINARY").unwrap();
    atomic_replace_executable(&target, &staged).unwrap();
    assert!(!staged.exists());
    assert_eq!(fs::read(&target).unwrap(), fake_pe);
    let old = dir.path().join("ClassroomTeacher.exe.old");
    assert_eq!(fs::read(&old).unwrap(), b"OLD_BINARY");

    let _ = srv.join();
}

#[test]
fn capture_screen_and_sidebar_config_persistence() {
    use cm_core::capture::capture_screen_jpeg;
    use cm_core::config::SavedCommand;

    for w in [0u32, 1920, 480] {
        let (ow, oh, jpg) = capture_screen_jpeg(w, 86, 1, false);
        assert!(ow > 0 && oh > 0);
        assert!(jpg.len() > 2 && jpg[0] == 0xFF && jpg[1] == 0xD8, "Invalid JPEG for width={w}");
    }

    let dir = tempdir().unwrap();
    let path = dir.path().join("teacher_v401.json");
    let mut cfg = TeacherConfig::default();
    cfg.sidebar_width = 312;
    cfg.sidebar_collapsed = true;
    cfg.saved_commands = vec![
        SavedCommand { name: "ВКЛ РОСКОМНАДЗОР".into(), script: "Write-Output ok".into() },
    ];
    save_config(&path, &cfg).unwrap();
    let loaded: TeacherConfig = load_config(&path);
    assert_eq!(loaded.sidebar_width, 312);
    assert!(loaded.sidebar_collapsed);
    assert_eq!(loaded.saved_commands.len(), 1);
    assert_eq!(loaded.saved_commands[0].name, "ВКЛ РОСКОМНАДЗОР");
}
