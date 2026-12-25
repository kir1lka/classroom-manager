//! Binary-framed async network protocol and UDP LAN discovery packet helpers.
//! 100% wire-compatible with Classroom Manager v1–v3.5.5 (`!IB` header, `!HHB` screen header, `CLRMGR1` UDP magic).

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const PROTOCOL_VERSION: u32 = 1;
pub const HEADER_SIZE: usize = 5; // u32 BE length + u8 MessageType
pub const SCREEN_HEADER_SIZE: usize = 5; // u16 BE width + u16 BE height + u8 ScreenMode
pub const FILE_ID_LEN: usize = 32;
pub const MAX_FRAME_SIZE: usize = 16 * 1024 * 1024; // 16 MiB safety limit
pub const DISCOVERY_MAGIC: &[u8] = b"CLRMGR1";

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Outgoing frame too large: {0} bytes")]
    FrameTooLarge(usize),
    #[error("Incoming frame exceeds max size: {0} bytes")]
    IncomingTooLarge(usize),
    #[error("Unknown message type: {0}")]
    UnknownMessageType(u8),
    #[error("Invalid screen mode: {0}")]
    InvalidScreenMode(u8),
    #[error("Payload too short: {0}")]
    PayloadTooShort(&'static str),
    #[error("Invalid JSON payload: {0}")]
    InvalidJson(String),
    #[error("Invalid transfer_id length: expected {FILE_ID_LEN} ASCII chars")]
    InvalidTransferId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MessageType {
    // Authentication & handshake
    AuthChallenge = 1,
    AuthResponse = 2,
    AuthResult = 3,

    // Session health
    Heartbeat = 10,
    HeartbeatAck = 11,

    // Command RPC
    CmdRequest = 20,
    CmdResponse = 21,

    // Screen streaming
    ScreenControl = 30,
    ScreenFrame = 31,

    // Remote mouse/keyboard/pointer/draw control
    RemoteInput = 40,

    // Chunked file transfer (Teacher -> Student)
    FileStart = 50,
    FileChunk = 51,
    FileEnd = 52,
    FileResult = 53,

    // Teacher screen demonstration broadcast (Teacher -> Students)
    DemoControl = 60,
    DemoFrame = 61,
}

impl TryFrom<u8> for MessageType {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::AuthChallenge),
            2 => Ok(Self::AuthResponse),
            3 => Ok(Self::AuthResult),
            10 => Ok(Self::Heartbeat),
            11 => Ok(Self::HeartbeatAck),
            20 => Ok(Self::CmdRequest),
            21 => Ok(Self::CmdResponse),
            30 => Ok(Self::ScreenControl),
            31 => Ok(Self::ScreenFrame),
            40 => Ok(Self::RemoteInput),
            50 => Ok(Self::FileStart),
            51 => Ok(Self::FileChunk),
            52 => Ok(Self::FileEnd),
            53 => Ok(Self::FileResult),
            60 => Ok(Self::DemoControl),
            61 => Ok(Self::DemoFrame),
            other => Err(ProtocolError::UnknownMessageType(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ScreenMode {
    #[default]
    Off = 0,
    Thumb = 1,
    Live = 2,
}

impl TryFrom<u8> for ScreenMode {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Off),
            1 => Ok(Self::Thumb),
            2 => Ok(Self::Live),
            other => Err(ProtocolError::InvalidScreenMode(other)),
        }
    }
}

/// Write a length-prefixed binary frame to an async stream.
pub async fn send_raw<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg_type: MessageType,
    payload: &[u8],
) -> Result<(), ProtocolError> {
    if payload.len() > MAX_FRAME_SIZE {
        return Err(ProtocolError::FrameTooLarge(payload.len()));
    }
    let len = payload.len() as u32;
    let mut buf = Vec::with_capacity(HEADER_SIZE + payload.len());
    buf.extend_from_slice(&len.to_be_bytes());
    buf.push(msg_type as u8);
    buf.extend_from_slice(payload);
    writer.write_all(&buf).await?;
    writer.flush().await?;
    Ok(())
}

/// Encode a JSON value as UTF-8 and transmit as a framed message.
pub async fn send_json<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    msg_type: MessageType,
    data: &T,
) -> Result<(), ProtocolError> {
    let payload = serde_json::to_vec(data)
        .map_err(|e| ProtocolError::InvalidJson(e.to_string()))?;
    send_raw(writer, msg_type, &payload).await
}

/// Read a single length-prefixed frame from an async stream.
pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<(MessageType, Vec<u8>), ProtocolError> {
    let mut header = [0u8; HEADER_SIZE];
    reader.read_exact(&mut header).await?;
    let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let raw_type = header[4];
    if length > MAX_FRAME_SIZE {
        return Err(ProtocolError::IncomingTooLarge(length));
    }
    let msg_type = MessageType::try_from(raw_type)?;
    let mut payload = vec![0u8; length];
    if length > 0 {
        reader.read_exact(&mut payload).await?;
    }
    Ok((msg_type, payload))
}

/// Decode a UTF-8 JSON object payload into `serde_json::Value`.
pub fn decode_json(payload: &[u8]) -> Result<Value, ProtocolError> {
    let v: Value = serde_json::from_slice(payload)
        .map_err(|e| ProtocolError::InvalidJson(e.to_string()))?;
    if !v.is_object() {
        return Err(ProtocolError::InvalidJson("Expected JSON object".to_string()));
    }
    Ok(v)
}

/// Decode a UTF-8 JSON payload directly into a typed struct.
pub fn decode_typed<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtocolError> {
    serde_json::from_slice(payload).map_err(|e| ProtocolError::InvalidJson(e.to_string()))
}

/// Pack screen dimensions, stream mode, and JPEG bytes into a `SCREEN_FRAME` payload.
pub fn pack_screen_frame(width: u16, height: u16, mode: ScreenMode, jpeg_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(SCREEN_HEADER_SIZE + jpeg_bytes.len());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.push(mode as u8);
    out.extend_from_slice(jpeg_bytes);
    out
}

/// Unpack a `SCREEN_FRAME` payload into `(width, height, mode, jpeg_bytes)`.
pub fn unpack_screen_frame(payload: &[u8]) -> Result<(u16, u16, ScreenMode, &[u8]), ProtocolError> {
    if payload.len() < SCREEN_HEADER_SIZE {
        return Err(ProtocolError::PayloadTooShort("Screen frame payload too short"));
    }
    let width = u16::from_be_bytes([payload[0], payload[1]]);
    let height = u16::from_be_bytes([payload[2], payload[3]]);
    let mode = ScreenMode::try_from(payload[4])?;
    Ok((width, height, mode, &payload[SCREEN_HEADER_SIZE..]))
}

/// Pack a 32-char ASCII hex `transfer_id` and raw chunk bytes.
pub fn pack_file_chunk(transfer_id: &str, chunk: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let tid = transfer_id.as_bytes();
    if tid.len() != FILE_ID_LEN || !tid.is_ascii() {
        return Err(ProtocolError::InvalidTransferId);
    }
    let mut out = Vec::with_capacity(FILE_ID_LEN + chunk.len());
    out.extend_from_slice(tid);
    out.extend_from_slice(chunk);
    Ok(out)
}

/// Unpack a `FILE_CHUNK` payload into `(transfer_id, chunk_bytes)`.
pub fn unpack_file_chunk(payload: &[u8]) -> Result<(String, &[u8]), ProtocolError> {
    if payload.len() < FILE_ID_LEN {
        return Err(ProtocolError::PayloadTooShort("File chunk payload too short"));
    }
    let tid = std::str::from_utf8(&payload[..FILE_ID_LEN])
        .map_err(|_| ProtocolError::InvalidTransferId)?
        .to_string();
    Ok((tid, &payload[FILE_ID_LEN..]))
}

/// Encode a UDP LAN discovery packet with magic header `CLRMGR1`.
pub fn encode_discovery_packet<T: Serialize>(data: &T) -> Vec<u8> {
    let mut out = Vec::with_capacity(DISCOVERY_MAGIC.len() + 128);
    out.extend_from_slice(DISCOVERY_MAGIC);
    if let Ok(json) = serde_json::to_vec(data) {
        out.extend_from_slice(&json);
    }
    out
}

/// Decode a UDP LAN discovery packet; returns `None` if magic header or JSON doesn't match.
pub fn decode_discovery_packet(raw: &[u8]) -> Option<Value> {
    if !raw.starts_with(DISCOVERY_MAGIC) {
        return None;
    }
    let val: Value = serde_json::from_slice(&raw[DISCOVERY_MAGIC.len()..]).ok()?;
    if val.is_object() { Some(val) } else { None }
}
