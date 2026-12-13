use rainfall_domain::SegmentMap;
use std::io::{self, Seek, SeekFrom, Write};
use thiserror::Error;
use tokio::{
    sync::{mpsc, oneshot},
    task::{self, JoinHandle},
};

pub const MAX_BLOCK: usize = 256 * 1024;
const QUEUE_DEPTH: usize = 8;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Run {
    pub task_id: i64,
    pub generation: i64,
}

/// Sequence numbers are assigned in submission order by the scheduler.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Position {
    pub run: Run,
    pub sequence: u64,
    pub segment: usize,
    pub offset: i64,
}

#[derive(Debug, Copy, Clone, Error, PartialEq, Eq)]
pub enum WriteError {
    #[error("obsolete task or sequence")]
    Stale,
    #[error("invalid block size or position")]
    InvalidBlock,
    #[error("insufficient disk space")]
    NoSpace,
    #[error("disk write failed")]
    DiskWrite,
    #[error("writer stopped")]
    Stopped,
}

impl From<io::Error> for WriteError {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::StorageFull {
            Self::NoSpace
        } else {
            Self::DiskWrite
        }
    }
}

type Receipt = Result<Position, WriteError>;
struct Block {
    position: Position,
    data: Box<[u8]>,
    reply: oneshot::Sender<Receipt>,
}

#[derive(Debug)]
pub struct Drain {
    pub run: Run,
    pub segments: SegmentMap,
    pub failure: Option<WriteError>,
}

/// One queue owns the only writable handle for a run. Await drain before reuse.
pub struct Writer {
    sender: mpsc::Sender<Block>,
    worker: JoinHandle<Drain>,
}

impl Writer {
    /// Start on the engine runtime with a verified file and validated checkpoint.
    pub fn start<W: Write + Seek + Send + 'static>(
        run: Run,
        mut file: W,
        mut segments: SegmentMap,
    ) -> Self {
        let (sender, mut receiver) = mpsc::channel::<Block>(QUEUE_DEPTH);
        let worker = task::spawn_blocking(move || {
            let mut last = None;
            let mut failure = None;
            while let Some(block) = receiver.blocking_recv() {
                let pos = block.position;
                if pos.run != run || last.is_some_and(|seq| seq >= pos.sequence) {
                    let _ = block.reply.send(Err(WriteError::Stale));
                    continue;
                }
                last = Some(pos.sequence);
                let result = write_block(&mut file, &mut segments, pos, &block.data);
                let _ = block.reply.send(result);
                if let Err(error) = result {
                    failure = Some(error);
                    break;
                }
            }
            Drain {
                run,
                segments,
                failure,
            }
        });
        Self { sender, worker }
    }

    /// Await capacity before requesting the next network block. A dropped
    /// receipt does not cancel a write that has already been accepted.
    pub async fn enqueue(
        &mut self,
        position: Position,
        data: Box<[u8]>,
    ) -> Result<oneshot::Receiver<Receipt>, WriteError> {
        if data.is_empty() || data.len() > MAX_BLOCK {
            return Err(WriteError::InvalidBlock);
        }
        let (reply, receipt) = oneshot::channel();
        self.sender
            .send(Block {
                position,
                data,
                reply,
            })
            .await
            .map_err(|_| WriteError::Stopped)?;
        Ok(receipt)
    }

    pub async fn drain(self) -> Result<Drain, WriteError> {
        drop(self.sender);
        self.worker.await.map_err(|_| WriteError::Stopped)
    }
}

fn write_block(
    file: &mut (impl Seek + Write),
    map: &mut SegmentMap,
    pos: Position,
    data: &[u8],
) -> Receipt {
    let row = map
        .rows()
        .get(pos.segment)
        .ok_or(WriteError::InvalidBlock)?;
    let end = pos
        .offset
        .checked_add(data.len() as i64)
        .ok_or(WriteError::InvalidBlock)?;
    if pos.offset != row.committed_offset || row.end.is_some_and(|limit| end > limit) {
        return Err(WriteError::InvalidBlock);
    }
    let offset = pos.offset as u64;
    if file.seek(SeekFrom::Start(offset))? != offset || file.write(data)? != data.len() {
        return Err(WriteError::DiskWrite);
    }
    map.acknowledge(pos.segment, end)
        .map_err(|_| WriteError::InvalidBlock)?;
    Ok(Position { offset: end, ..pos })
}

#[cfg(test)]
mod tests;
