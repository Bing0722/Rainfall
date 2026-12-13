use super::*;
use crate::SegmentPlanner;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Cursor};
use tokio::runtime::Runtime;

const RUN: Run = Run {
    task_id: 1,
    generation: 2,
};
fn pos(sequence: u64, offset: i64) -> Position {
    Position {
        run: RUN,
        sequence,
        segment: 0,
        offset,
    }
}
fn plan(size: i64) -> SegmentMap {
    SegmentPlanner::default()
        .plan(Some(size), false, false)
        .unwrap()
}

struct Fault {
    cursor: Cursor<Vec<u8>>,
    full: bool,
}
impl Seek for Fault {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        self.cursor.seek(p)
    }
}
impl Write for Fault {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.cursor.position() == 0 {
            return self.cursor.write(data);
        }
        if self.full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.cursor.write(&data[..1])
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn first_short_write_or_full_disk_stops_at_previous_checkpoint() {
    Runtime::new().unwrap().block_on(async {
        for (full, error) in [(true, WriteError::NoSpace), (false, WriteError::DiskWrite)] {
            let mut writer = Writer::start(
                RUN,
                Fault {
                    cursor: Cursor::default(),
                    full,
                },
                plan(4),
            );
            let first = writer.enqueue(pos(1, 0), Box::new([1, 2])).await.unwrap();
            let second = writer.enqueue(pos(2, 2), Box::new([3, 4])).await.unwrap();
            let outcome = writer.drain().await.unwrap();
            assert_eq!(first.await.unwrap(), Ok(pos(1, 2)));
            assert_eq!(second.await.unwrap(), Err(error));
            assert_eq!(outcome.failure, Some(error));
            assert_eq!(outcome.segments.downloaded(), 2);
        }
    })
}

#[test]
fn stale_blocks_cannot_advance_the_file() {
    Runtime::new().unwrap().block_on(async {
        let mut writer = Writer::start(RUN, Cursor::new(Vec::new()), plan(3));
        let mut old = pos(99, 0);
        old.run.generation -= 1;
        for (p, result) in [
            (old, Err(WriteError::Stale)),
            (pos(2, 0), Ok(pos(2, 1))),
            (pos(1, 1), Err(WriteError::Stale)),
            (pos(2, 1), Err(WriteError::Stale)),
        ] {
            assert_eq!(
                writer
                    .enqueue(p, Box::new([1]))
                    .await
                    .unwrap()
                    .await
                    .unwrap(),
                result
            );
        }
        assert!(matches!(
            writer
                .enqueue(pos(3, 1), vec![1; MAX_BLOCK + 1].into())
                .await,
            Err(WriteError::InvalidBlock)
        ));
        assert_eq!(writer.drain().await.unwrap().segments.downloaded(), 1);
    })
}

#[test]
fn refuses_gaps_overruns_and_overflow_before_io() {
    let mut file = Cursor::new(Vec::new());
    let mut map = plan(1);
    for p in [pos(1, 1), pos(1, -1), pos(1, i64::MAX), pos(1, 0)] {
        assert_eq!(
            write_block(&mut file, &mut map, p, &[1, 2]),
            Err(WriteError::InvalidBlock)
        );
    }
    assert!(file.into_inner().is_empty());
}

#[test]
fn queued_file_matches_100_mib_source_after_drain() {
    let path =
        std::env::temp_dir().join(format!("rainfall-{}-writer-test.bin", std::process::id()));
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    let blocks = 400;
    let size = blocks * MAX_BLOCK as i64;
    file.set_len(size as u64).unwrap();
    let mut source = Sha256::new();
    let handle = file.try_clone().unwrap();
    let result = Runtime::new().unwrap().block_on(async {
        let mut writer = Writer::start(RUN, handle, plan(size));
        for n in 0..blocks {
            let data = vec![n as u8; MAX_BLOCK];
            source.update(&data);
            drop(
                writer
                    .enqueue(pos(n as u64, n * MAX_BLOCK as i64), data.into())
                    .await
                    .unwrap(),
            );
        }
        writer.drain().await.unwrap()
    });
    file.rewind().unwrap();
    let mut actual = Sha256::new();
    let mut buffer = vec![0; MAX_BLOCK];
    loop {
        let n = io::Read::read(&mut file, &mut buffer).unwrap();
        if n == 0 {
            break;
        }
        actual.update(&buffer[..n]);
    }
    drop(file);
    std::fs::remove_file(path).unwrap();
    assert_eq!(result.failure, None);
    assert_eq!(result.segments.downloaded(), size);
    assert_eq!(source.finalize(), actual.finalize());
}
