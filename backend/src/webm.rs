pub const MAX_AUDIO_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_DURATION_MS: u64 = 60_000;

const ID_EBML: u32 = 0x1A45_DFA3;
const ID_DOC_TYPE: u32 = 0x4282;
const ID_SEGMENT: u32 = 0x1853_8067;
const ID_INFO: u32 = 0x1549_A966;
const ID_TIMESTAMP_SCALE: u32 = 0x2A_D7B1;
const ID_DURATION: u32 = 0x4489;
const ID_CLUSTER: u32 = 0x1F43_B675;
const ID_CLUSTER_TIMESTAMP: u32 = 0xE7;
const ID_SIMPLE_BLOCK: u32 = 0xA3;
const ID_BLOCK_GROUP: u32 = 0xA0;
const ID_BLOCK: u32 = 0xA1;
const ID_BLOCK_DURATION: u32 = 0x9B;

const ID_SEEK_HEAD: u32 = 0x114D_9B74;
const ID_TRACKS: u32 = 0x1654_AE6B;
const ID_TRACK_ENTRY: u32 = 0xAE;
const ID_TRACK_TYPE: u32 = 0x83;
const ID_CUES: u32 = 0x1C53_BB6B;
const ID_ATTACHMENTS: u32 = 0x1941_A469;
const ID_CHAPTERS: u32 = 0x1043_A770;
const ID_TAGS: u32 = 0x1254_C367;

const TRACK_TYPE_VIDEO: u64 = 1;
const TRACK_TYPE_AUDIO: u64 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebmError {
    Empty,
    TooLarge,
    InvalidContentType,
    InvalidContainer(&'static str),
    DurationMissing,
    DurationZero,
    DurationTooLong(u64),
}

impl std::fmt::Display for WebmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "audio payload is empty"),
            Self::TooLarge => write!(f, "audio file exceeds maximum size of 5 MB"),
            Self::InvalidContentType => write!(f, "only audio/webm content type is accepted"),
            Self::InvalidContainer(msg) => write!(f, "invalid webm container: {msg}"),
            Self::DurationMissing => write!(f, "could not determine audio duration"),
            Self::DurationZero => write!(f, "audio duration must be greater than 0 ms"),
            Self::DurationTooLong(ms) => {
                write!(
                    f,
                    "audio duration {ms} ms exceeds maximum of {MAX_DURATION_MS} ms"
                )
            }
        }
    }
}

pub fn is_valid_webm_content_type(content_type: Option<&str>) -> bool {
    let Some(ct) = content_type else {
        return false;
    };
    let media_type = ct.split(';').next().unwrap_or("").trim();
    media_type.eq_ignore_ascii_case("audio/webm")
}

pub fn validate_and_extract_duration_ms(data: &[u8]) -> Result<u64, WebmError> {
    if data.is_empty() {
        return Err(WebmError::Empty);
    }
    if data.len() > MAX_AUDIO_BYTES {
        return Err(WebmError::TooLarge);
    }

    let mut pos = 0usize;
    let (ebml_id, ebml_size) = read_element_header(data, &mut pos)?;
    if ebml_id != ID_EBML {
        return Err(WebmError::InvalidContainer("missing EBML header"));
    }
    let ebml_len = match ebml_size {
        EbmlSize::Known(n) => usize::try_from(n)
            .map_err(|_| WebmError::InvalidContainer("EBML header size overflow"))?,
        EbmlSize::Unknown => {
            return Err(WebmError::InvalidContainer(
                "EBML header cannot have unknown size",
            ));
        }
    };
    let ebml_end = pos
        .checked_add(ebml_len)
        .filter(|&end| end <= data.len())
        .ok_or(WebmError::InvalidContainer("truncated EBML header"))?;

    validate_ebml_doctype(&data[pos..ebml_end])?;
    pos = ebml_end;

    let mut saw_segment = false;
    let mut timestamp_scale_ns: u64 = 1_000_000;
    let mut info_duration_ticks: Option<f64> = None;
    let mut max_cluster_end_ticks: Option<u64> = None;
    let mut track_flags = TrackFlags::default();

    while pos < data.len() {
        let (id, size) = read_element_header(data, &mut pos)?;
        let elem_end = resolve_end(pos, size, data.len())?;
        if id == ID_SEGMENT {
            saw_segment = true;
            parse_segment(
                &data[pos..elem_end],
                &mut timestamp_scale_ns,
                &mut info_duration_ticks,
                &mut max_cluster_end_ticks,
                &mut track_flags,
            )?;
            break;
        }
        pos = elem_end;
    }

    if !saw_segment {
        return Err(WebmError::InvalidContainer("missing Segment element"));
    }
    if track_flags.has_video {
        return Err(WebmError::InvalidContainer(
            "video tracks are not allowed in audio/webm",
        ));
    }
    if !track_flags.has_audio {
        return Err(WebmError::InvalidContainer("missing audio track"));
    }

    let info_ms = match info_duration_ticks {
        Some(ticks) => {
            if !ticks.is_finite() || ticks < 0.0 {
                return Err(WebmError::InvalidContainer("invalid duration value"));
            }
            let ms = (ticks * (timestamp_scale_ns as f64)) / 1_000_000.0;
            if !ms.is_finite() || ms > (u64::MAX as f64) {
                return Err(WebmError::InvalidContainer("duration overflow"));
            }
            Some(ms.round() as u64)
        }
        None => None,
    };

    let cluster_ms = match max_cluster_end_ticks {
        Some(ticks) => {
            let nanos = (ticks as u128).saturating_mul(timestamp_scale_ns as u128);
            let ms = (nanos + 500_000) / 1_000_000;
            Some(u64::try_from(ms).map_err(|_| WebmError::InvalidContainer("duration overflow"))?)
        }
        None => None,
    };

    let duration_ms = match (info_ms, cluster_ms) {
        (Some(i), Some(c)) => i.max(c),
        (Some(i), None) => i,
        (None, Some(c)) => c,
        (None, None) => return Err(WebmError::DurationMissing),
    };

    if duration_ms == 0 {
        return Err(WebmError::DurationZero);
    }
    if duration_ms > MAX_DURATION_MS {
        return Err(WebmError::DurationTooLong(duration_ms));
    }
    Ok(duration_ms)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EbmlSize {
    Known(u64),
    Unknown,
}

fn is_segment_level_id(id: u32) -> bool {
    matches!(
        id,
        ID_EBML
            | ID_SEGMENT
            | ID_SEEK_HEAD
            | ID_INFO
            | ID_TRACKS
            | ID_CLUSTER
            | ID_CUES
            | ID_ATTACHMENTS
            | ID_CHAPTERS
            | ID_TAGS
    )
}

fn read_element_id(data: &[u8], pos: &mut usize) -> Result<u32, WebmError> {
    let first = *data
        .get(*pos)
        .ok_or(WebmError::InvalidContainer("unexpected EOF reading ID"))?;
    let lz = first.leading_zeros();
    if lz > 3 {
        return Err(WebmError::InvalidContainer("invalid element ID"));
    }
    let len = (lz + 1) as usize;
    let slice = data
        .get(*pos..*pos + len)
        .ok_or(WebmError::InvalidContainer("truncated element ID"))?;
    let mut id = 0u32;
    for &b in slice {
        id = (id << 8) | u32::from(b);
    }
    *pos += len;
    Ok(id)
}

fn read_vint_size(data: &[u8], pos: &mut usize) -> Result<EbmlSize, WebmError> {
    let first = *data
        .get(*pos)
        .ok_or(WebmError::InvalidContainer("unexpected EOF reading size"))?;
    let lz = first.leading_zeros();
    if lz > 7 {
        return Err(WebmError::InvalidContainer("invalid VINT size"));
    }
    let len = (lz + 1) as usize;
    let slice = data
        .get(*pos..*pos + len)
        .ok_or(WebmError::InvalidContainer("truncated VINT size"))?;
    let mask = if lz == 7 { 0 } else { 0xFFu8 >> (lz + 1) };
    let mut val = u64::from(first & mask);
    for &b in &slice[1..] {
        val = (val << 8) | u64::from(b);
    }
    *pos += len;
    let unknown_sentinel = (1u64 << (7 * len)) - 1;
    if val == unknown_sentinel {
        Ok(EbmlSize::Unknown)
    } else {
        Ok(EbmlSize::Known(val))
    }
}

fn read_element_header(data: &[u8], pos: &mut usize) -> Result<(u32, EbmlSize), WebmError> {
    let id = read_element_id(data, pos)?;
    let size = read_vint_size(data, pos)?;
    Ok((id, size))
}

fn resolve_end(pos: usize, size: EbmlSize, limit: usize) -> Result<usize, WebmError> {
    match size {
        EbmlSize::Unknown => Ok(limit),
        EbmlSize::Known(n) => {
            let len = usize::try_from(n)
                .map_err(|_| WebmError::InvalidContainer("element size overflow"))?;
            pos.checked_add(len)
                .filter(|&end| end <= limit)
                .ok_or(WebmError::InvalidContainer("truncated element payload"))
        }
    }
}

fn read_uint(bytes: &[u8]) -> Result<u64, WebmError> {
    if bytes.len() > 8 {
        return Err(WebmError::InvalidContainer("invalid uint length"));
    }
    let mut val = 0u64;
    for &b in bytes {
        val = (val << 8) | u64::from(b);
    }
    Ok(val)
}

fn read_float(bytes: &[u8]) -> Result<f64, WebmError> {
    match bytes.len() {
        4 => Ok(f64::from(f32::from_be_bytes(
            bytes.try_into().expect("4 bytes"),
        ))),
        8 => Ok(f64::from_be_bytes(bytes.try_into().expect("8 bytes"))),
        _ => Err(WebmError::InvalidContainer("invalid float length")),
    }
}

fn validate_ebml_doctype(header: &[u8]) -> Result<(), WebmError> {
    let mut pos = 0;
    let mut doctype: Option<&str> = None;
    while pos < header.len() {
        let (id, size) = read_element_header(header, &mut pos)?;
        let end = resolve_end(pos, size, header.len())?;
        if id == ID_DOC_TYPE {
            let raw = std::str::from_utf8(&header[pos..end])
                .map_err(|_| WebmError::InvalidContainer("non-utf8 DocType"))?;
            doctype = Some(raw.trim_end_matches('\0'));
        }
        pos = end;
    }
    match doctype {
        Some("webm") => Ok(()),
        _ => Err(WebmError::InvalidContainer("DocType must be webm")),
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct TrackFlags {
    has_audio: bool,
    has_video: bool,
}

fn parse_segment(
    seg: &[u8],
    timestamp_scale_ns: &mut u64,
    info_duration_ticks: &mut Option<f64>,
    max_cluster_end_ticks: &mut Option<u64>,
    track_flags: &mut TrackFlags,
) -> Result<(), WebmError> {
    let mut pos = 0;
    while pos < seg.len() {
        let (id, size) = read_element_header(seg, &mut pos)?;
        match id {
            ID_INFO => {
                let end = resolve_end(pos, size, seg.len())?;
                parse_info(&seg[pos..end], timestamp_scale_ns, info_duration_ticks)?;
                pos = end;
            }
            ID_TRACKS => {
                let end = resolve_end(pos, size, seg.len())?;
                parse_tracks(&seg[pos..end], track_flags)?;
                pos = end;
            }
            ID_CLUSTER => {
                let next_pos = match size {
                    EbmlSize::Known(n) => {
                        let end = resolve_end(pos, EbmlSize::Known(n), seg.len())?;
                        parse_cluster(&seg[pos..end], max_cluster_end_ticks)?;
                        end
                    }
                    EbmlSize::Unknown => {
                        let consumed =
                            parse_unknown_size_cluster(&seg[pos..], max_cluster_end_ticks)?;
                        pos + consumed
                    }
                };
                pos = next_pos;
            }
            _ => match size {
                EbmlSize::Known(_) => {
                    pos = resolve_end(pos, size, seg.len())?;
                }
                EbmlSize::Unknown => break,
            },
        }
    }
    Ok(())
}

fn parse_tracks(tracks: &[u8], flags: &mut TrackFlags) -> Result<(), WebmError> {
    let mut pos = 0;
    while pos < tracks.len() {
        let (id, size) = read_element_header(tracks, &mut pos)?;
        let end = resolve_end(pos, size, tracks.len())?;
        if id == ID_TRACK_ENTRY {
            let mut epos = pos;
            while epos < end {
                let (cid, csize) = read_element_header(tracks, &mut epos)?;
                let cend = resolve_end(epos, csize, end)?;
                if cid == ID_TRACK_TYPE {
                    match read_uint(&tracks[epos..cend])? {
                        TRACK_TYPE_AUDIO => flags.has_audio = true,
                        TRACK_TYPE_VIDEO => flags.has_video = true,
                        _ => {}
                    }
                }
                epos = cend;
            }
        }
        pos = end;
    }
    Ok(())
}

fn parse_info(
    info: &[u8],
    timestamp_scale_ns: &mut u64,
    info_duration_ticks: &mut Option<f64>,
) -> Result<(), WebmError> {
    let mut pos = 0;
    while pos < info.len() {
        let (id, size) = read_element_header(info, &mut pos)?;
        let end = resolve_end(pos, size, info.len())?;
        match id {
            ID_TIMESTAMP_SCALE => {
                let scale = read_uint(&info[pos..end])?;
                if scale == 0 {
                    return Err(WebmError::InvalidContainer("TimestampScale cannot be 0"));
                }
                *timestamp_scale_ns = scale;
            }
            ID_DURATION => {
                *info_duration_ticks = Some(read_float(&info[pos..end])?);
            }
            _ => {}
        }
        pos = end;
    }
    Ok(())
}

fn parse_cluster(cluster: &[u8], max_end_ticks: &mut Option<u64>) -> Result<(), WebmError> {
    let mut pos = 0;
    let mut cluster_ts: u64 = 0;
    while pos < cluster.len() {
        let (id, size) = read_element_header(cluster, &mut pos)?;
        let end = resolve_end(pos, size, cluster.len())?;
        handle_cluster_child(id, &cluster[pos..end], &mut cluster_ts, max_end_ticks)?;
        pos = end;
    }
    Ok(())
}

fn parse_unknown_size_cluster(
    data: &[u8],
    max_end_ticks: &mut Option<u64>,
) -> Result<usize, WebmError> {
    let mut pos = 0;
    let mut cluster_ts: u64 = 0;
    while pos < data.len() {
        let elem_start = pos;
        let (id, size) = read_element_header(data, &mut pos)?;
        if is_segment_level_id(id) {
            return Ok(elem_start);
        }
        if matches!(size, EbmlSize::Unknown) {
            return Err(WebmError::InvalidContainer(
                "unknown size not allowed for cluster child",
            ));
        }
        let end = resolve_end(pos, size, data.len())?;
        handle_cluster_child(id, &data[pos..end], &mut cluster_ts, max_end_ticks)?;
        pos = end;
    }
    Ok(pos)
}

fn handle_cluster_child(
    id: u32,
    payload: &[u8],
    cluster_ts: &mut u64,
    max_end_ticks: &mut Option<u64>,
) -> Result<(), WebmError> {
    match id {
        ID_CLUSTER_TIMESTAMP => {
            *cluster_ts = read_uint(payload)?;
            update_max(max_end_ticks, *cluster_ts);
        }
        ID_SIMPLE_BLOCK => {
            if let Some(rel) = read_block_rel_timestamp(payload) {
                let ts = cluster_ts.saturating_add_signed(i64::from(rel));
                update_max(max_end_ticks, ts);
            }
        }
        ID_BLOCK_GROUP => {
            let mut bpos = 0;
            let mut block_ts: Option<u64> = None;
            let mut block_dur: u64 = 0;
            while bpos < payload.len() {
                let (bid, bsize) = read_element_header(payload, &mut bpos)?;
                let bend = resolve_end(bpos, bsize, payload.len())?;
                match bid {
                    ID_BLOCK => {
                        if let Some(rel) = read_block_rel_timestamp(&payload[bpos..bend]) {
                            block_ts = Some(cluster_ts.saturating_add_signed(i64::from(rel)));
                        }
                    }
                    ID_BLOCK_DURATION => {
                        block_dur = read_uint(&payload[bpos..bend])?;
                    }
                    _ => {}
                }
                bpos = bend;
            }
            if let Some(ts) = block_ts {
                update_max(max_end_ticks, ts.saturating_add(block_dur));
            }
        }
        _ => {}
    }
    Ok(())
}

fn read_block_rel_timestamp(block: &[u8]) -> Option<i16> {
    let mut pos = 0;
    let _track = read_vint_size(block, &mut pos).ok()?;
    let rel_bytes = block.get(pos..pos + 2)?;
    Some(i16::from_be_bytes([rel_bytes[0], rel_bytes[1]]))
}

fn update_max(slot: &mut Option<u64>, val: u64) {
    *slot = Some(slot.map_or(val, |cur| cur.max(val)));
}

pub fn build_webm_with_duration(duration_ms: u64) -> Vec<u8> {
    build_webm_custom("webm", 1_000_000, Some(duration_ms as f64), false)
}

pub fn build_webm_custom(
    doctype: &str,
    timestamp_scale_ns: u64,
    duration_ticks: Option<f64>,
    use_f32: bool,
) -> Vec<u8> {
    let mut header_body = Vec::new();
    push_element(&mut header_body, ID_DOC_TYPE, doctype.as_bytes());

    let mut info_body = Vec::new();
    push_element(
        &mut info_body,
        ID_TIMESTAMP_SCALE,
        &encode_uint(timestamp_scale_ns),
    );
    if let Some(d) = duration_ticks {
        if use_f32 {
            push_element(&mut info_body, ID_DURATION, &(d as f32).to_be_bytes());
        } else {
            push_element(&mut info_body, ID_DURATION, &d.to_be_bytes());
        }
    }

    let mut seg_body = Vec::new();
    push_element(&mut seg_body, ID_INFO, &info_body);
    push_track_type(&mut seg_body, TRACK_TYPE_AUDIO);

    let mut out = Vec::new();
    push_element(&mut out, ID_EBML, &header_body);
    push_element(&mut out, ID_SEGMENT, &seg_body);
    out
}

pub fn build_webm_from_clusters(clusters: &[(u64, Vec<i16>)], unknown_sizes: bool) -> Vec<u8> {
    let mut header_body = Vec::new();
    push_element(&mut header_body, ID_DOC_TYPE, b"webm");

    let mut info_body = Vec::new();
    push_element(&mut info_body, ID_TIMESTAMP_SCALE, &encode_uint(1_000_000));

    let mut seg_body = Vec::new();
    push_element(&mut seg_body, ID_INFO, &info_body);
    push_track_type(&mut seg_body, TRACK_TYPE_AUDIO);

    for (cluster_ts, rels) in clusters {
        let mut cbody = Vec::new();
        push_element(&mut cbody, ID_CLUSTER_TIMESTAMP, &encode_uint(*cluster_ts));
        for &rel in rels {
            let mut block = vec![0x81]; // track 1 VINT
            block.extend_from_slice(&rel.to_be_bytes());
            block.push(0x80); // flags
            block.extend_from_slice(&[0u8; 4]);
            push_element(&mut cbody, ID_SIMPLE_BLOCK, &block);
        }
        if unknown_sizes {
            push_id(&mut seg_body, ID_CLUSTER);
            seg_body.extend_from_slice(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
            seg_body.extend_from_slice(&cbody);
        } else {
            push_element(&mut seg_body, ID_CLUSTER, &cbody);
        }
    }

    let mut out = Vec::new();
    push_element(&mut out, ID_EBML, &header_body);
    if unknown_sizes {
        push_id(&mut out, ID_SEGMENT);
        out.extend_from_slice(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        out.extend_from_slice(&seg_body);
    } else {
        push_element(&mut out, ID_SEGMENT, &seg_body);
    }
    out
}

fn push_track_type(seg_body: &mut Vec<u8>, track_type: u64) {
    let mut track_entry = Vec::new();
    push_element(&mut track_entry, ID_TRACK_TYPE, &encode_uint(track_type));
    let mut tracks_body = Vec::new();
    push_element(&mut tracks_body, ID_TRACK_ENTRY, &track_entry);
    push_element(seg_body, ID_TRACKS, &tracks_body);
}

fn push_id(out: &mut Vec<u8>, id: u32) {
    let bytes = id.to_be_bytes();
    let start = bytes.iter().position(|&b| b != 0).unwrap_or(3);
    out.extend_from_slice(&bytes[start..]);
}

fn push_vint_size(out: &mut Vec<u8>, size: usize) {
    let s = size as u64;
    if s < 0x7F {
        out.push((s as u8) | 0x80);
    } else if s < 0x3FFF {
        out.push(((s >> 8) as u8) | 0x40);
        out.push((s & 0xFF) as u8);
    } else if s < 0x1F_FFFF {
        out.push(((s >> 16) as u8) | 0x20);
        out.push(((s >> 8) & 0xFF) as u8);
        out.push((s & 0xFF) as u8);
    } else {
        out.push(((s >> 24) as u8) | 0x10);
        out.push(((s >> 16) & 0xFF) as u8);
        out.push(((s >> 8) & 0xFF) as u8);
        out.push((s & 0xFF) as u8);
    }
}

fn push_element(out: &mut Vec<u8>, id: u32, payload: &[u8]) {
    push_id(out, id);
    push_vint_size(out, payload.len());
    out.extend_from_slice(payload);
}

fn encode_uint(val: u64) -> Vec<u8> {
    if val == 0 {
        return vec![0];
    }
    let bytes = val.to_be_bytes();
    let start = bytes.iter().position(|&b| b != 0).unwrap_or(7);
    bytes[start..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn rejects_empty_and_oversized() {
        assert_eq!(validate_and_extract_duration_ms(&[]), Err(WebmError::Empty));
        let mut big = build_webm_with_duration(1000);
        big.resize(MAX_AUDIO_BYTES + 1, 0);
        assert_eq!(
            validate_and_extract_duration_ms(&big),
            Err(WebmError::TooLarge)
        );
    }

    #[test]
    fn accepts_content_type_variants_and_rejects_others() {
        assert!(is_valid_webm_content_type(Some("audio/webm")));
        assert!(is_valid_webm_content_type(Some("AUDIO/WEBM; codecs=opus")));
        assert!(!is_valid_webm_content_type(Some("audio/mpeg")));
        assert!(!is_valid_webm_content_type(Some("video/webm")));
        assert!(!is_valid_webm_content_type(None));
    }

    #[test]
    fn rejects_video_tracks_missing_tracks_and_spoofed_duration() {
        let mut header = Vec::new();
        push_element(&mut header, ID_DOC_TYPE, b"webm");
        let mut info = Vec::new();
        push_element(&mut info, ID_TIMESTAMP_SCALE, &encode_uint(1_000_000));
        push_element(&mut info, ID_DURATION, &1000.0f64.to_be_bytes());

        // Missing Tracks element
        let mut seg_no_tracks = Vec::new();
        push_element(&mut seg_no_tracks, ID_INFO, &info);
        let mut no_tracks = Vec::new();
        push_element(&mut no_tracks, ID_EBML, &header);
        push_element(&mut no_tracks, ID_SEGMENT, &seg_no_tracks);
        assert!(matches!(
            validate_and_extract_duration_ms(&no_tracks),
            Err(WebmError::InvalidContainer(_))
        ));

        // Video track present
        let mut seg_video = Vec::new();
        push_element(&mut seg_video, ID_INFO, &info);
        push_track_type(&mut seg_video, TRACK_TYPE_AUDIO);
        push_track_type(&mut seg_video, TRACK_TYPE_VIDEO);
        let mut with_video = Vec::new();
        push_element(&mut with_video, ID_EBML, &header);
        push_element(&mut with_video, ID_SEGMENT, &seg_video);
        assert!(matches!(
            validate_and_extract_duration_ms(&with_video),
            Err(WebmError::InvalidContainer(_))
        ));

        // Spoofed Info.Duration = 1000 ms while cluster runs past 60_000 ms
        let mut seg_spoof = Vec::new();
        push_element(&mut seg_spoof, ID_INFO, &info);
        push_track_type(&mut seg_spoof, TRACK_TYPE_AUDIO);
        let mut cluster = Vec::new();
        push_element(&mut cluster, ID_CLUSTER_TIMESTAMP, &encode_uint(90_000));
        push_element(&mut seg_spoof, ID_CLUSTER, &cluster);
        let mut spoofed = Vec::new();
        push_element(&mut spoofed, ID_EBML, &header);
        push_element(&mut spoofed, ID_SEGMENT, &seg_spoof);
        assert_eq!(
            validate_and_extract_duration_ms(&spoofed),
            Err(WebmError::DurationTooLong(90_000))
        );
    }

    proptest! {
        #[test]
        fn parser_never_panics_on_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..2048)) {
            let _ = validate_and_extract_duration_ms(&data);
        }

        #[test]
        fn roundtrip_info_duration_f64(
            duration_ms in 1u64..=MAX_DURATION_MS,
            scale_idx in 0usize..4
        ) {
            let scales = [100_000u64, 500_000, 1_000_000, 2_000_000];
            let scale = scales[scale_idx];
            let ticks = (duration_ms as f64) * 1_000_000.0 / (scale as f64);
            let bytes = build_webm_custom("webm", scale, Some(ticks), false);
            prop_assert_eq!(validate_and_extract_duration_ms(&bytes), Ok(duration_ms));
        }

        #[test]
        fn roundtrip_info_duration_f32(duration_ms in 1u64..=MAX_DURATION_MS) {
            let bytes = build_webm_custom("webm", 1_000_000, Some(duration_ms as f64), true);
            prop_assert_eq!(validate_and_extract_duration_ms(&bytes), Ok(duration_ms));
        }

        #[test]
        fn rejects_duration_above_limit(duration_ms in (MAX_DURATION_MS + 1)..=600_000) {
            let bytes = build_webm_with_duration(duration_ms);
            prop_assert_eq!(
                validate_and_extract_duration_ms(&bytes),
                Err(WebmError::DurationTooLong(duration_ms))
            );
        }

        #[test]
        fn rejects_zero_duration(_dummy in 0u8..1) {
            let bytes = build_webm_with_duration(0);
            prop_assert_eq!(validate_and_extract_duration_ms(&bytes), Err(WebmError::DurationZero));
        }

        #[test]
        fn rejects_non_webm_doctype(dt in "[a-z]{1,12}".prop_filter("not webm", |s| s != "webm")) {
            let bytes = build_webm_custom(&dt, 1_000_000, Some(1000.0), false);
            prop_assert!(matches!(
                validate_and_extract_duration_ms(&bytes),
                Err(WebmError::InvalidContainer(_))
            ));
        }

        #[test]
        fn roundtrip_mediarecorder_cluster_duration(
            base_ts in 1u64..=50_000,
            rel in 0i16..=5_000,
            unknown_sizes in any::<bool>()
        ) {
            let expected = base_ts + rel as u64;
            let bytes = build_webm_from_clusters(&[(0, vec![0]), (base_ts, vec![rel])], unknown_sizes);
            prop_assert_eq!(validate_and_extract_duration_ms(&bytes), Ok(expected));
        }
    }
}
