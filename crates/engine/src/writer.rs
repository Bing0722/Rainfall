use rainfall_domain::SegmentMap;
use std::io::{self, Seek, SeekFrom, Write};
use thiserror::Error;
use tokio::{
    sync::{mpsc, oneshot},
    task::{self, JoinHandle},
};

pub const MAX_BLOCK: usize = 256 * 1024;
const QUEUE_DEPTH: usize = 8;

/// 同一任务可以多次执行。写入者只接收本代的数据，避免旧请求污染重建后的文件。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Run {
    pub task_id: i64,
    pub generation: i64,
}

/// 传输层按提交顺序分配序号，同一代的所有分段共用一条递增序列。
/// `offset` 是绝对文件偏移。提交时指向块首，成功回执中指向块尾的下一个字节。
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

/// 写入者退出时的最终段表。即使写入失败，之前完整写入的块仍计入进度。
#[derive(Debug)]
pub struct Drain {
    pub run: Run,
    pub segments: SegmentMap,
    pub failure: Option<WriteError>,
}

/// 每代只有一个写入者持有可写句柄，保证定位和写入不会被其他分段打断。
/// 重用或重建文件前必须等待 [Writer::drain]，过滤旧回执无法阻止旧句柄写盘。
pub struct Writer {
    sender: mpsc::Sender<Block>,
    worker: JoinHandle<Drain>,
}

impl Writer {
    /// 调用方须先核对文件身份和检查点，再在引擎运行时启动写入者。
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
                // 先核对代次再更新序号，否则旧代的大序号会让本代的合法块被拒绝。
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

    /// 队列满时，调用方应等到入队后再读取下一块，限制网络缓冲占用。
    /// 入队成功只表示已接收。丢弃回执不会取消写入，进度必须以成功回执为准。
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

    /// 关闭入口并等待工作线程退出。调用方还要检查 [Drain::failure] 才能确认写入结果。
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
    // 各段可以交错写入，但段内必须连续，否则恢复时会跳过中间未写的字节。
    if pos.offset != row.committed_offset || row.end.is_some_and(|limit| end > limit) {
        return Err(WriteError::InvalidBlock);
    }
    let offset = pos.offset as u64;
    // 保留单次 write，避免 write_all 自动补写掩盖短写。失败时整块都不推进偏移（ADR-011）。
    if file.seek(SeekFrom::Start(offset))? != offset || file.write(data)? != data.len() {
        return Err(WriteError::DiskWrite);
    }
    map.acknowledge(pos.segment, end)
        .map_err(|_| WriteError::InvalidBlock)?;
    Ok(Position { offset: end, ..pos })
}

#[cfg(test)]
mod tests;
