use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bidirectional control channel back to the Android server (e.g. toggling phone microphone).
#[derive(Clone)]
pub struct ControlWriter {
    stream: Arc<Mutex<Option<TcpStream>>>,
    /// Set by `shutdown()` so sources without a socket (iOS USB / AirPlay) stop blocking.
    stop: Option<Arc<AtomicBool>>,
}

impl ControlWriter {
    pub fn new(stream: Option<TcpStream>) -> Self {
        Self {
            stream: Arc::new(Mutex::new(stream)),
            stop: None,
        }
    }

    pub fn with_stop_flag(stop: Arc<AtomicBool>) -> Self {
        Self {
            stop: Some(stop),
            ..Self::new(None)
        }
    }

    /// Creates a no-op control writer for platforms without a back-channel (e.g. iOS).
    pub fn noop() -> Self {
        Self::new(None)
    }

    pub fn replace_stream(&self, new_stream: Option<TcpStream>) {
        if let Ok(mut guard) = self.stream.lock() {
            *guard = new_stream;
        }
    }

    pub fn set_mic_enabled(&mut self, enabled: bool) {
        if let Ok(mut guard) = self.stream.lock() {
            if let Some(ref mut s) = *guard {
                let cmd: [u8; 1] = [if enabled { 1 } else { 0 }];
                let _ = s.write_all(&cmd);
                let _ = s.flush();
            }
        }
    }

    pub fn request_keyframe(&mut self) {
        if let Ok(mut guard) = self.stream.lock() {
            if let Some(ref mut s) = *guard {
                let cmd: [u8; 1] = [b'K'];
                let _ = s.write_all(&cmd);
                let _ = s.flush();
            }
        }
    }

    pub fn shutdown(&self) {
        if let Some(ref stop) = self.stop {
            stop.store(true, Ordering::SeqCst);
        }
        if let Ok(guard) = self.stream.lock() {
            if let Some(ref s) = *guard {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
    }
}

pub const CODEC_ID_H264: u32 = 0x6832_3634; // "h264"
pub const PACKET_FLAG_CONFIG: u64 = 1 << 63;
pub const PACKET_FLAG_KEY_FRAME: u64 = 1 << 62;
pub const PACKET_FLAG_AUDIO: u64 = 1 << 61;
pub const PACKET_FLAG_HEARTBEAT: u64 = 1 << 60;
pub const PTS_MASK: u64 =
    !(PACKET_FLAG_CONFIG | PACKET_FLAG_KEY_FRAME | PACKET_FLAG_AUDIO | PACKET_FLAG_HEARTBEAT);

/// The server sends video or a heartbeat at least every second, so this long without bytes is a dead link.
const STALL_TIMEOUT: Duration = Duration::from_secs(5);
/// AAC packets (~47/s) without any video or heartbeat before the video path counts as dead (~5s).
const MAX_AUDIO_WITHOUT_VIDEO: u32 = 250;

/// Initial stream geometry negotiated during handshake.
#[derive(Debug, Clone, Copy)]
pub struct StreamHeader {
    pub codec_id: u32,
    pub width: u32,
    pub height: u32,
    pub framed: bool,
}

/// Reference-counted H.264 NAL or PCM audio packet shared zero-copy between the MP4 muxer,
/// the real-time audio playback device, and the hardware video decoder pipeline.
#[derive(Debug, Clone)]
pub struct NalPacket {
    pub pts_us: u64,
    pub is_config: bool,
    pub is_keyframe: bool,
    pub is_audio: bool,
    pub payload: Arc<[u8]>,
    pub received_at: Instant,
}

/// Physical or wireless transport platform for a connected mobile device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevicePlatform {
    AndroidUsb,
    IosUsb,
    IosAirPlay,
}

impl DevicePlatform {
    pub fn label(self) -> &'static str {
        match self {
            DevicePlatform::AndroidUsb => "Android USB",
            DevicePlatform::IosUsb => "iOS USB",
            DevicePlatform::IosAirPlay => "iOS AirPlay",
        }
    }
}

/// Platform-agnostic video/audio packet source consumed by the decoder and muxer pipeline.
pub trait PacketSource: Send {
    fn header(&self) -> StreamHeader;
    fn read_packet(&mut self) -> io::Result<Option<NalPacket>>;
    fn control_writer(&self) -> ControlWriter;
    fn platform(&self) -> DevicePlatform;
    fn device_name(&self) -> &str;
    fn shutdown(&mut self) {}
}

impl PacketSource for StreamReader<TcpStream> {
    fn header(&self) -> StreamHeader {
        self.header
    }

    fn read_packet(&mut self) -> io::Result<Option<NalPacket>> {
        match self.next_packet()? {
            Some(arc_pkt) => Ok(Some(Arc::try_unwrap(arc_pkt).unwrap_or_else(|a| (*a).clone()))),
            None => Ok(None),
        }
    }

    fn control_writer(&self) -> ControlWriter {
        ControlWriter::new(self.control_stream.as_ref().and_then(|s| s.try_clone().ok()))
    }

    fn platform(&self) -> DevicePlatform {
        DevicePlatform::AndroidUsb
    }

    fn device_name(&self) -> &str {
        "Android Device"
    }

    fn shutdown(&mut self) {
        let _ = self.reader.shutdown(std::net::Shutdown::Both);
        if let Some(ref s) = self.control_stream {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// Connects to the forwarded ADB server socket and reads framed or raw Annex-B NAL packets.
pub struct StreamReader<R: Read> {
    reader: R,
    header: StreamHeader,
    raw_buffer: Vec<u8>,
    synthetic_pts_us: u64,
    control_stream: Option<TcpStream>,
    audio_without_video: u32,
}

impl StreamReader<TcpStream> {
    pub fn connect(addr: &str) -> io::Result<Self> {
        let max_attempts = 35;
        let mut last_err = io::Error::new(io::ErrorKind::ConnectionRefused, "Failed to connect");
        for attempt in 1..=max_attempts {
            match TcpStream::connect(addr) {
                Ok(stream) => match Self::from_tcp_stream(stream) {
                    Ok(reader) => return Ok(reader),
                    Err(e) => {
                        last_err = e;
                        if attempt < max_attempts {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                        }
                    }
                },
                Err(e) => {
                    last_err = e;
                    if attempt < max_attempts {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                    }
                }
            }
        }
        Err(last_err)
    }

    /// Initializes a `StreamReader` from an already-connected `TcpStream`
    /// over the local ADB USB port-forwarded tunnel.
    pub fn from_tcp_stream(stream: TcpStream) -> io::Result<Self> {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(3000)));
        let control_clone = stream.try_clone().ok();
        let mut reader = Self::new(stream)?;
        // Framed streams carry heartbeats; raw Annex-B has none, so it must never time out.
        let timeout = reader.header.framed.then_some(STALL_TIMEOUT);
        let _ = reader.reader.set_read_timeout(timeout);
        reader.control_stream = control_clone;
        Ok(reader)
    }

    pub fn take_control_writer(&mut self) -> ControlWriter {
        ControlWriter::new(self.control_stream.take())
    }

    pub fn take_control_stream(&mut self) -> Option<TcpStream> {
        self.control_stream.take()
    }
}

impl<R: Read> StreamReader<R> {
    pub fn new(mut reader: R) -> io::Result<Self> {
        let mut first4 = [0u8; 4];
        reader.read_exact(&mut first4)?;
        let magic = u32::from_be_bytes(first4);

        if magic == CODEC_ID_H264 {
            let mut dims = [0u8; 8];
            reader.read_exact(&mut dims)?;
            let width = u32::from_be_bytes([dims[0], dims[1], dims[2], dims[3]]);
            let height = u32::from_be_bytes([dims[4], dims[5], dims[6], dims[7]]);
            Ok(Self {
                reader,
                header: StreamHeader {
                    codec_id: magic,
                    width,
                    height,
                    framed: true,
                },
                raw_buffer: Vec::new(),
                synthetic_pts_us: 0,
                control_stream: None,
                audio_without_video: 0,
            })
        } else {
            // Raw Annex-B stream mode: seed the internal buffer with the first 4 bytes
            let mut raw_buffer = Vec::with_capacity(256 * 1024);
            raw_buffer.extend_from_slice(&first4);
            Ok(Self {
                reader,
                header: StreamHeader {
                    codec_id: CODEC_ID_H264,
                    width: 1080,
                    height: 2400,
                    framed: false,
                },
                raw_buffer,
                synthetic_pts_us: 0,
                control_stream: None,
                audio_without_video: 0,
            })
        }
    }

    pub fn header(&self) -> StreamHeader {
        self.header
    }

    /// Reads the next H.264 NAL packet from the socket.
    /// Returns `Ok(None)` on clean EOF.
    pub fn next_packet(&mut self) -> io::Result<Option<Arc<NalPacket>>> {
        if self.header.framed {
            self.read_framed_packet()
        } else {
            self.read_raw_annexb_packet()
        }
    }

    fn read_framed_packet(&mut self) -> io::Result<Option<Arc<NalPacket>>> {
        loop {
            let mut meta = [0u8; 12];
            if !read_exact_or_eof(&mut self.reader, &mut meta)? {
                return Ok(None);
            }

            let pts_and_flags = u64::from_be_bytes([
                meta[0], meta[1], meta[2], meta[3], meta[4], meta[5], meta[6], meta[7],
            ]);
            let size = u32::from_be_bytes([meta[8], meta[9], meta[10], meta[11]]) as usize;

            if size == 0 || size > 64 * 1024 * 1024 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid NAL packet size: {} bytes", size),
                ));
            }

            let mut buf = vec![0u8; size];
            read_exact_resilient(&mut self.reader, &mut buf)?;

            if (pts_and_flags & PACKET_FLAG_HEARTBEAT) != 0 {
                self.audio_without_video = 0;
                continue;
            }

            let is_config = (pts_and_flags & PACKET_FLAG_CONFIG) != 0;
            let is_keyframe = (pts_and_flags & PACKET_FLAG_KEY_FRAME) != 0;
            let is_audio = (pts_and_flags & PACKET_FLAG_AUDIO) != 0;
            // Only AAC counts (PCM doubles the rate and isn't keyframe-flagged).
            if !is_audio {
                self.audio_without_video = 0;
            } else if is_keyframe {
                self.audio_without_video += 1;
                if self.audio_without_video >= MAX_AUDIO_WITHOUT_VIDEO {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Video stalled while audio kept arriving",
                    ));
                }
            }

            let pts_us = if is_config {
                0
            } else {
                pts_and_flags & PTS_MASK
            };

            return Ok(Some(Arc::new(NalPacket {
                pts_us,
                is_config,
                is_keyframe,
                is_audio,
                payload: Arc::from(buf),
                received_at: Instant::now(),
            })));
        }
    }

    fn read_raw_annexb_packet(&mut self) -> io::Result<Option<Arc<NalPacket>>> {
        let mut temp = [0u8; 32 * 1024];
        loop {
            if let Some(split_idx) = find_next_annexb_unit_boundary(&self.raw_buffer) {
                let unit: Vec<u8> = self.raw_buffer.drain(..split_idx).collect();
                let (is_config, is_keyframe) = classify_annexb_payload(&unit);
                let pts_us = if is_config {
                    0
                } else {
                    let pts = self.synthetic_pts_us;
                    self.synthetic_pts_us += 16_667; // 60 FPS (16.667 ms)
                    pts
                };
                return Ok(Some(Arc::new(NalPacket {
                    pts_us,
                    is_config,
                    is_keyframe,
                    is_audio: false,
                    payload: Arc::from(unit),
                    received_at: Instant::now(),
                })));
            }

            let n = self.reader.read(&mut temp)?;
            if n == 0 {
                if self.raw_buffer.is_empty() {
                    return Ok(None);
                }
                let unit: Vec<u8> = self.raw_buffer.drain(..).collect();
                let (is_config, is_keyframe) = classify_annexb_payload(&unit);
                let pts_us = if is_config { 0 } else { self.synthetic_pts_us };
                return Ok(Some(Arc::new(NalPacket {
                    pts_us,
                    is_config,
                    is_keyframe,
                    is_audio: false,
                    payload: Arc::from(unit),
                    received_at: Instant::now(),
                })));
            }
            self.raw_buffer.extend_from_slice(&temp[..n]);
        }
    }
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<bool> {
    let mut read = 0;
    while read < buf.len() {
        match reader.read(&mut buf[read..]) {
            Ok(0) => {
                if read == 0 {
                    return Ok(false);
                }
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Unexpected EOF in packet header",
                ));
            }
            Ok(n) => read += n,
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

fn read_exact_resilient<R: Read>(reader: &mut R, buf: &mut [u8]) -> io::Result<()> {
    let mut read = 0;
    while read < buf.len() {
        match reader.read(&mut buf[read..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Unexpected EOF in packet payload",
                ));
            }
            Ok(n) => read += n,
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Scans an Annex-B byte buffer for individual NAL units (without start codes).
pub fn split_annexb_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut nals = Vec::new();
    let mut starts = Vec::new();

    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            if data[i + 2] == 1 {
                starts.push((i, i + 3));
                i += 3;
                continue;
            } else if i + 4 <= data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                starts.push((i, i + 4));
                i += 4;
                continue;
            }
        }
        i += 1;
    }

    for idx in 0..starts.len() {
        let payload_start = starts[idx].1;
        let payload_end = if idx + 1 < starts.len() {
            starts[idx + 1].0
        } else {
            data.len()
        };
        if payload_start < payload_end {
            nals.push(&data[payload_start..payload_end]);
        }
    }
    nals
}

/// Extracts SPS (NAL type 7) and PPS (NAL type 8) from an Annex-B buffer.
pub fn extract_sps_pps(data: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let mut sps = None;
    let mut pps = None;
    for nal in split_annexb_nals(data) {
        if nal.is_empty() {
            continue;
        }
        let nal_type = nal[0] & 0x1F;
        if nal_type == 7 && sps.is_none() {
            sps = Some(nal.to_vec());
        } else if nal_type == 8 && pps.is_none() {
            pps = Some(nal.to_vec());
        }
    }
    (sps, pps)
}

/// Converts Annex-B start-code prefixed NAL units into 4-byte big-endian length-prefixed AVCC format
/// suitable for MP4 `mdat` sample payloads (filtering out SPS/PPS config NALs if desired).
pub fn annexb_to_avcc_sample(data: &[u8]) -> Vec<u8> {
    let nals = split_annexb_nals(data);
    let mut out = Vec::with_capacity(data.len() + 16);
    for nal in nals {
        if nal.is_empty() {
            continue;
        }
        let nal_type = nal[0] & 0x1F;
        // Skip SPS (7) and PPS (8) in sample data when stored in avcC box
        if nal_type == 7 || nal_type == 8 {
            continue;
        }
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
    out
}

fn first_nal_type(buf: &[u8]) -> Option<u8> {
    if buf.len() >= 4 && buf[0] == 0 && buf[1] == 0 && buf[2] == 1 {
        Some(buf[3] & 0x1F)
    } else if buf.len() >= 5 && buf[0] == 0 && buf[1] == 0 && buf[2] == 0 && buf[3] == 1 {
        Some(buf[4] & 0x1F)
    } else {
        None
    }
}

fn find_next_annexb_unit_boundary(buf: &[u8]) -> Option<usize> {
    if buf.len() < 8 {
        return None;
    }
    let first_is_config = matches!(first_nal_type(buf), Some(7 | 8));
    let mut i = 4;
    while i + 4 <= buf.len() {
        if buf[i] == 0 && buf[i + 1] == 0 {
            let next_hdr_idx = if buf[i + 2] == 1 {
                Some(i + 3)
            } else if buf[i + 2] == 0 && buf[i + 3] == 1 {
                Some(i + 4)
            } else {
                None
            };
            if let Some(hdr_idx) = next_hdr_idx {
                if hdr_idx < buf.len() {
                    let next_type = buf[hdr_idx] & 0x1F;
                    // Group consecutive SPS (7) + PPS (8) NALs into a single codec config packet
                    if first_is_config && (next_type == 7 || next_type == 8) {
                        i = hdr_idx;
                        continue;
                    }
                    return Some(i);
                } else {
                    return None;
                }
            }
        }
        i += 1;
    }
    None
}

fn classify_annexb_payload(data: &[u8]) -> (bool, bool) {
    let mut has_config = false;
    let mut has_idr = false;
    let mut has_slice = false;
    for nal in split_annexb_nals(data) {
        if let Some(&header) = nal.first() {
            match header & 0x1F {
                7 | 8 => has_config = true,
                5 => {
                    has_idr = true;
                    has_slice = true;
                }
                1 => has_slice = true,
                _ => {}
            }
        }
    }
    (has_config && !has_slice, has_idr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_framed_stream_parsing() {
        let mut wire = Vec::new();
        // 12-byte stream header
        wire.extend_from_slice(&CODEC_ID_H264.to_be_bytes());
        wire.extend_from_slice(&1920u32.to_be_bytes());
        wire.extend_from_slice(&1080u32.to_be_bytes());

        // Packet 1: SPS/PPS config packet
        let config_nal = b"\x00\x00\x00\x01\x67\x42\x00\x1f\x00\x00\x00\x01\x68\xce\x3c\x80";
        wire.extend_from_slice(&PACKET_FLAG_CONFIG.to_be_bytes());
        wire.extend_from_slice(&(config_nal.len() as u32).to_be_bytes());
        wire.extend_from_slice(config_nal);

        // Packet 2: IDR keyframe at PTS=16667us
        let idr_nal = b"\x00\x00\x00\x01\x65\x88\x84\x21";
        let pts_flags = PACKET_FLAG_KEY_FRAME | 16_667;
        wire.extend_from_slice(&pts_flags.to_be_bytes());
        wire.extend_from_slice(&(idr_nal.len() as u32).to_be_bytes());
        wire.extend_from_slice(idr_nal);

        let mut reader = StreamReader::new(Cursor::new(wire)).unwrap();
        assert_eq!(reader.header().width, 1920);
        assert_eq!(reader.header().height, 1080);
        assert!(reader.header().framed);

        let pkt1 = reader.next_packet().unwrap().unwrap();
        assert!(pkt1.is_config);
        assert!(!pkt1.is_keyframe);
        let (sps, pps) = extract_sps_pps(&pkt1.payload);
        assert_eq!(sps.unwrap(), vec![0x67, 0x42, 0x00, 0x1f]);
        assert_eq!(pps.unwrap(), vec![0x68, 0xce, 0x3c, 0x80]);

        let pkt2 = reader.next_packet().unwrap().unwrap();
        assert!(!pkt2.is_config);
        assert!(pkt2.is_keyframe);
        assert_eq!(pkt2.pts_us, 16_667);
        assert_eq!(&*pkt2.payload, idr_nal);

        assert!(reader.next_packet().unwrap().is_none());
    }

    #[test]
    fn test_heartbeat_skipped_and_timeout_is_an_error() {
        let mut wire = Vec::new();
        wire.extend_from_slice(&CODEC_ID_H264.to_be_bytes());
        wire.extend_from_slice(&720u32.to_be_bytes());
        wire.extend_from_slice(&1280u32.to_be_bytes());
        wire.extend_from_slice(&PACKET_FLAG_HEARTBEAT.to_be_bytes());
        wire.extend_from_slice(&1u32.to_be_bytes());
        wire.push(0);
        let idr = b"\x00\x00\x00\x01\x65\x88";
        wire.extend_from_slice(&(PACKET_FLAG_KEY_FRAME | 7).to_be_bytes());
        wire.extend_from_slice(&(idr.len() as u32).to_be_bytes());
        wire.extend_from_slice(idr);

        struct ThenTimeout(Cursor<Vec<u8>>);
        impl Read for ThenTimeout {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                match self.0.read(buf)? {
                    0 => Err(io::ErrorKind::TimedOut.into()),
                    n => Ok(n),
                }
            }
        }

        let mut reader = StreamReader::new(ThenTimeout(Cursor::new(wire))).unwrap();
        let pkt = reader.next_packet().unwrap().unwrap();
        assert_eq!(pkt.pts_us, 7);
        assert_eq!(&*pkt.payload, idr);
        assert_eq!(reader.next_packet().unwrap_err().kind(), io::ErrorKind::TimedOut);
    }

    #[test]
    fn test_raw_annexb_stream_grouping() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let sender = std::thread::spawn(move || {
            let mut client = TcpStream::connect(addr).unwrap();
            // Send raw Annex-B SPS + PPS + IDR + P-frame over direct TCP (no 12-byte header)
            let raw_stream = b"\x00\x00\x00\x01\x67\x42\x00\x1f\
                               \x00\x00\x00\x01\x68\xce\x3c\x80\
                               \x00\x00\x00\x01\x65\x88\x84\x21\
                               \x00\x00\x00\x01\x41\x9a\x22\x11";
            client.write_all(raw_stream).unwrap();
        });

        let (accepted, _) = listener.accept().unwrap();
        let mut reader = StreamReader::from_tcp_stream(accepted).unwrap();
        assert!(!reader.header().framed);

        // Packet 1 should group both SPS (7) and PPS (8) into one config packet
        let pkt_cfg = reader.next_packet().unwrap().unwrap();
        assert!(pkt_cfg.is_config);
        let (sps, pps) = extract_sps_pps(&pkt_cfg.payload);
        assert_eq!(sps.unwrap(), vec![0x67, 0x42, 0x00, 0x1f]);
        assert_eq!(pps.unwrap(), vec![0x68, 0xce, 0x3c, 0x80]);

        // Packet 2 should be the IDR keyframe
        let pkt_idr = reader.next_packet().unwrap().unwrap();
        assert!(pkt_idr.is_keyframe);
        assert!(!pkt_idr.is_config);

        // Packet 3 should be the non-IDR P-frame
        let pkt_p = reader.next_packet().unwrap().unwrap();
        assert!(!pkt_p.is_keyframe);
        assert!(!pkt_p.is_config);

        sender.join().unwrap();
    }

    #[test]
    fn test_device_platform_labels_and_noop_control() {
        assert_eq!(DevicePlatform::AndroidUsb.label(), "Android USB");
        assert_eq!(DevicePlatform::IosUsb.label(), "iOS USB");
        assert_eq!(DevicePlatform::IosAirPlay.label(), "iOS AirPlay");

        let mut noop = ControlWriter::noop();
        noop.set_mic_enabled(true);
        noop.request_keyframe();
        noop.shutdown();
    }

    #[test]
    fn test_packet_source_for_stream_reader_tcp() {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let sender = std::thread::spawn(move || {
            let mut client = TcpStream::connect(addr).unwrap();
            let mut wire = Vec::new();
            wire.extend_from_slice(&CODEC_ID_H264.to_be_bytes());
            wire.extend_from_slice(&1280u32.to_be_bytes());
            wire.extend_from_slice(&720u32.to_be_bytes());
            let idr = b"\x00\x00\x00\x01\x65\x88\x84\x21";
            wire.extend_from_slice(&(PACKET_FLAG_KEY_FRAME | 42).to_be_bytes());
            wire.extend_from_slice(&(idr.len() as u32).to_be_bytes());
            wire.extend_from_slice(idr);
            client.write_all(&wire).unwrap();
        });

        let (accepted, _) = listener.accept().unwrap();
        let mut source: Box<dyn PacketSource> =
            Box::new(StreamReader::from_tcp_stream(accepted).unwrap());
        assert_eq!(source.platform(), DevicePlatform::AndroidUsb);
        assert_eq!(source.device_name(), "Android Device");
        assert_eq!(source.header().width, 1280);
        assert_eq!(source.header().height, 720);

        let pkt = source.read_packet().unwrap().unwrap();
        assert!(pkt.is_keyframe);
        assert_eq!(pkt.pts_us, 42);
        assert!(source.read_packet().unwrap().is_none());
        source.shutdown();

        sender.join().unwrap();
    }
}
