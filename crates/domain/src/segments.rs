use thiserror::Error;

/// Raw checkpoint row. Only a validated map may be used for transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub start: i64,
    pub end: Option<i64>,
    pub committed_offset: i64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SegmentError {
    #[error("segments do not cover the representation")]
    Coverage,
    #[error("invalid committed offset")]
    Offset,
    #[error("premature end of stream")]
    Incomplete,
}

/// Contiguous half-open intervals; all committed offsets are absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentMap {
    total: Option<i64>,
    rows: Vec<Segment>,
}

impl SegmentMap {
    pub fn unknown() -> Self {
        Self {
            total: None,
            rows: vec![Segment {
                start: 0,
                end: None,
                committed_offset: 0,
            }],
        }
    }
    pub fn restore(total: Option<i64>, rows: Vec<Segment>) -> Result<Self, SegmentError> {
        let mut cursor = Some(0);
        for row in &rows {
            if cursor != Some(row.start)
                || match row.end {
                    Some(end) => end <= row.start,
                    None => rows.len() != 1,
                }
            {
                return Err(SegmentError::Coverage);
            }
            if row.committed_offset < row.start
                || row.end.is_some_and(|end| row.committed_offset > end)
            {
                return Err(SegmentError::Offset);
            }
            cursor = row.end;
        }
        if cursor != total {
            return Err(SegmentError::Coverage);
        }
        Ok(Self { total, rows })
    }

    pub fn rows(&self) -> &[Segment] {
        &self.rows
    }
    pub fn total(&self) -> Option<i64> {
        self.total
    }
    pub fn downloaded(&self) -> i64 {
        self.rows.iter().map(|s| s.committed_offset - s.start).sum()
    }

    pub fn percent(&self, state: crate::TaskState) -> Option<f64> {
        match self.total? {
            0 if state == crate::TaskState::Completed => Some(100.0),
            0 => Some(0.0),
            size => Some(self.downloaded() as f64 / size as f64 * 100.0),
        }
    }

    /// Called by the scheduler only after a full write in the current generation.
    pub fn acknowledge(&mut self, index: usize, offset: i64) -> Result<(), SegmentError> {
        let row = self.rows.get_mut(index).ok_or(SegmentError::Coverage)?;
        if offset < row.committed_offset || row.end.is_some_and(|e| offset > e) {
            return Err(SegmentError::Offset);
        }
        row.committed_offset = offset;
        Ok(())
    }

    /// Only a clean EOF may seal an unknown-length stream.
    pub fn finish(&mut self) -> Result<(), SegmentError> {
        let done = self.downloaded();
        match self.total {
            Some(size) if size != done => return Err(SegmentError::Incomplete),
            None => {
                self.total = Some(done);
                if done == 0 {
                    self.rows.clear()
                } else {
                    self.rows[0].end = Some(done)
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TaskState::*;
    fn row(start: i64, end: Option<i64>, committed_offset: i64) -> Segment {
        Segment {
            start,
            end,
            committed_offset,
        }
    }
    #[test]
    fn rejects_invalid_checkpoints() {
        for rows in [
            vec![],
            vec![row(1, Some(4), 1)],
            vec![row(0, Some(4), 5)],
            vec![row(0, Some(4), -1)],
            vec![row(0, Some(0), 0), row(0, Some(4), 0)],
            vec![row(0, Some(3), 0), row(2, Some(4), 2)],
            vec![row(0, Some(2), 0), row(3, Some(4), 3)],
            vec![row(0, None, 0)],
        ] {
            assert!(SegmentMap::restore(Some(4), rows).is_err());
        }
        assert!(SegmentMap::restore(None, vec![row(0, Some(1), 0), row(1, None, 1)]).is_err());
    }
    #[test]
    fn absolute_progress_is_weighted_and_monotone() {
        let mut map =
            SegmentMap::restore(Some(10), vec![row(0, Some(8), 1), row(8, Some(10), 8)]).unwrap();
        map.acknowledge(1, 10).unwrap();
        assert!(map.acknowledge(1, 9).is_err());
        assert!(map.acknowledge(0, 9).is_err());
        assert_eq!(map.percent(Downloading), Some(30.0));
        assert_eq!(map.finish(), Err(SegmentError::Incomplete));
        map.acknowledge(0, 8).unwrap();
        map.finish().unwrap();
    }
    #[test]
    fn unknown_length_seals_at_eof_including_empty() {
        for size in [0, 1, i64::MAX] {
            let mut map = SegmentMap::restore(None, vec![row(0, None, 0)]).unwrap();
            map.acknowledge(0, size).unwrap();
            assert_eq!(map.percent(Downloading), None);
            map.finish().unwrap();
            assert_eq!(map.total(), Some(size));
            assert_eq!(map.rows().is_empty(), size == 0);
            if size == 0 {
                assert_eq!(map.percent(Downloading), Some(0.0));
            }
            assert_eq!(map.percent(Completed), Some(100.0));
        }
    }
}
