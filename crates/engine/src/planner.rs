use rainfall_domain::{Segment, SegmentError, SegmentMap};

const MIB: i64 = 1024 * 1024;

pub struct SegmentPlanner {
    limit: i64,
}

impl Default for SegmentPlanner {
    fn default() -> Self {
        Self::new(4)
    }
}

impl SegmentPlanner {
    pub fn new(limit: u8) -> Self {
        Self {
            limit: i64::from(limit.clamp(1, 6)),
        }
    }

    pub fn plan(
        &self,
        total: Option<i64>,
        supports_range: bool,
        has_strong_validator: bool,
    ) -> Result<SegmentMap, SegmentError> {
        let Some(size) = total else {
            return SegmentMap::restore(
                None,
                vec![Segment {
                    start: 0,
                    end: None,
                    committed_offset: 0,
                }],
            );
        };
        if size <= 0 {
            return SegmentMap::restore(total, Vec::new());
        }
        let count = if supports_range && has_strong_validator && size >= 2 * MIB {
            (1 + (size - 1) / (8 * MIB)).min(self.limit)
        } else {
            1
        };
        let mut start = 0;
        let mut rows = Vec::new();
        for i in 0..count {
            let end = start + size / count + i64::from(i < size % count);
            rows.push(Segment {
                start,
                end: Some(end),
                committed_offset: start,
            });
            start = end;
        }
        SegmentMap::restore(total, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds_and_fallbacks() {
        let planner = SegmentPlanner::default();
        for (size, n) in [
            (0, 0),
            (1, 1),
            (2 * MIB - 1, 1),
            (2 * MIB, 1),
            (2 * MIB + 1, 1),
            (8 * MIB - 1, 1),
            (8 * MIB, 1),
            (8 * MIB + 1, 2),
            (20 * MIB, 3),
            (i64::MAX, 4),
        ] {
            let map = planner.plan(Some(size), true, true).unwrap();
            assert_eq!(map.rows().len(), n);
            if n == 2 {
                assert_eq!(map.rows()[0].end, Some(4 * MIB + 1));
            }
        }
        assert!(planner.plan(Some(-1), true, true).is_err());
        assert_eq!(planner.plan(None, true, true).unwrap().rows()[0].end, None);
        for (ranges, strong) in [(true, false), (false, true), (false, false)] {
            assert_eq!(
                planner
                    .plan(Some(i64::MAX), ranges, strong)
                    .unwrap()
                    .rows()
                    .len(),
                1
            );
        }
    }

    #[test]
    fn contiguous_for_seeded_sizes() {
        let mut seed = 42_u64;
        for limit in (0..=9).cycle().take(2048) {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let size = (seed >> 1) as i64;
            let map = SegmentPlanner::new(limit)
                .plan(Some(size), true, true)
                .unwrap();
            assert_eq!(map.downloaded(), 0);
            assert!(map.rows().len() <= usize::from(limit.clamp(1, 6)));
            let mut cursor = 0;
            for s in map.rows() {
                assert_eq!(s.start, cursor);
                cursor = s.end.unwrap();
                assert!(cursor > s.start);
            }
            assert_eq!(cursor, size);
        }
    }
}
