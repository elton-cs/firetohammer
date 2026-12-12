#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64,
}

impl ByteRange {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start).saturating_add(1)
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn content_range_header(&self, total_len: u64) -> String {
        format!("bytes {}-{}/{total_len}", self.start, self.end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
    Malformed,
    Unsatisfiable,
}

pub fn parse_byte_range(header: &str, total_len: u64) -> Result<ByteRange, RangeError> {
    let trimmed = header.trim();
    let (unit, rest) = trimmed.split_once('=').ok_or(RangeError::Malformed)?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return Err(RangeError::Malformed);
    }
    let spec = rest.trim();
    if spec.is_empty() || spec.contains(',') {
        return Err(RangeError::Malformed);
    }
    let (start_s, end_s) = spec.split_once('-').ok_or(RangeError::Malformed)?;
    let start_s = start_s.trim();
    let end_s = end_s.trim();

    if start_s.is_empty() && end_s.is_empty() {
        return Err(RangeError::Malformed);
    }

    if total_len == 0 {
        return Err(RangeError::Unsatisfiable);
    }

    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().map_err(|_| RangeError::Malformed)?;
        if suffix == 0 {
            return Err(RangeError::Unsatisfiable);
        }
        let start = total_len.saturating_sub(suffix);
        return Ok(ByteRange {
            start,
            end: total_len - 1,
        });
    }

    let start: u64 = start_s.parse().map_err(|_| RangeError::Malformed)?;
    if end_s.is_empty() {
        if start >= total_len {
            return Err(RangeError::Unsatisfiable);
        }
        return Ok(ByteRange {
            start,
            end: total_len - 1,
        });
    }

    let end: u64 = end_s.parse().map_err(|_| RangeError::Malformed)?;
    if start > end || start >= total_len {
        return Err(RangeError::Unsatisfiable);
    }
    Ok(ByteRange {
        start,
        end: end.min(total_len - 1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn unit_prefix_is_case_insensitive() {
        assert_eq!(
            parse_byte_range("BYTES=0-9", 100),
            Ok(ByteRange { start: 0, end: 9 })
        );
        assert_eq!(
            parse_byte_range("items=0-9", 100),
            Err(RangeError::Malformed)
        );
    }

    proptest! {
        #[test]
        fn arbitrary_headers_never_panic_and_valid_ranges_respect_bounds(
            header in ".*",
            total_len in 0u64..100_000
        ) {
            if let Ok(r) = parse_byte_range(&header, total_len) {
                prop_assert!(total_len > 0);
                prop_assert!(r.start <= r.end);
                prop_assert!(r.end < total_len);
                prop_assert!(!r.is_empty() && r.len() <= total_len);
            }
        }

        #[test]
        fn closed_range_semantics(
            total_len in 1u64..100_000,
            start in 0u64..120_000,
            end in 0u64..120_000
        ) {
            let header = format!("bytes={start}-{end}");
            let res = parse_byte_range(&header, total_len);
            if start <= end && start < total_len {
                let r = res.unwrap();
                prop_assert_eq!(r.start, start);
                prop_assert_eq!(r.end, end.min(total_len - 1));
                prop_assert_eq!(r.len(), r.end - r.start + 1);
            } else {
                prop_assert_eq!(res, Err(RangeError::Unsatisfiable));
            }
        }

        #[test]
        fn open_ended_range_semantics(
            total_len in 1u64..100_000,
            start in 0u64..120_000
        ) {
            let header = format!("bytes={start}-");
            let res = parse_byte_range(&header, total_len);
            if start < total_len {
                let r = res.unwrap();
                prop_assert_eq!(r.start, start);
                prop_assert_eq!(r.end, total_len - 1);
            } else {
                prop_assert_eq!(res, Err(RangeError::Unsatisfiable));
            }
        }

        #[test]
        fn suffix_range_semantics(
            total_len in 1u64..100_000,
            suffix in 0u64..120_000
        ) {
            let header = format!("bytes=-{suffix}");
            let res = parse_byte_range(&header, total_len);
            if suffix == 0 {
                prop_assert_eq!(res, Err(RangeError::Unsatisfiable));
            } else {
                let r = res.unwrap();
                prop_assert_eq!(r.start, total_len.saturating_sub(suffix));
                prop_assert_eq!(r.end, total_len - 1);
                prop_assert_eq!(r.len(), suffix.min(total_len));
            }
        }
    }
}
