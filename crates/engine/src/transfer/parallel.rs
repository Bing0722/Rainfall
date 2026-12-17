use super::*;
use rainfall_domain::TaskRecord;
use std::sync::Arc;
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinSet,
};

pub(crate) enum Prepared {
    Single(FullResponse),
    Ranges { client: HttpClient, limit: usize },
}

impl HttpClient {
    pub(crate) async fn prepare(
        &self,
        t: &mut TaskRecord,
        limit: u8,
    ) -> Result<(Prepared, String, String), TransferError> {
        let proof = self.probe(&t.url).await?;
        let planner = SegmentPlanner::new(limit);
        if t.path.is_some() {
            let p = proof.as_ref().ok_or(TransferError::Restart)?;
            if t.final_url.as_deref() != Some(p.url.as_str())
                || t.validator.as_ref() != Some(&p.token)
                || t.segments.total() != Some(p.total)
                || t.segments.downloaded() >= p.total
            {
                return Err(TransferError::Restart);
            }
        } else if let Some(p) = &proof {
            t.segments = planner
                .plan(Some(p.total), true, true)
                .map_err(|_| TransferError::InvalidResponse)?;
        }
        let (prepared, url, headers) = if t.path.is_some() || t.segments.rows().len() > 1 {
            let p = proof.ok_or(TransferError::Restart)?;
            t.final_url = Some(p.url.to_string());
            t.validator = Some(p.token);
            (
                Prepared::Ranges {
                    client: self.clone(),

                    limit: limit.clamp(1, 6) as usize,
                },
                p.url,
                p.headers,
            )
        } else {
            let full = self.single_with_proof(&t.url, None, proof).await?;
            t.segments = planner
                .plan(full.total(), false, false)
                .map_err(|_| TransferError::InvalidResponse)?;
            t.final_url = Some(full.final_url().to_string());
            t.validator = full.validator().map(str::to_owned);
            let url = full.final_url().clone();
            let headers = full.headers().clone();
            (Prepared::Single(full), url, headers)
        };
        let tail = url.path().rsplit('/').next().unwrap_or_default().to_owned();
        let disposition = headers
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        Ok((prepared, disposition, tail))
    }
}

struct Pending {
    segment: usize,
    offset: i64,
    data: Box<[u8]>,
    ack: oneshot::Sender<i64>,
}

impl Prepared {
    pub(crate) async fn save_controlled(
        self,
        run: Run,
        file: File,
        task: TaskRecord,
        mut stop: oneshot::Receiver<()>,
        mut progress: impl FnMut(Position),
    ) -> Result<TransferReport, TransferError> {
        let (client, limit) = match self {
            Self::Single(full) => return full.save_controlled(run, file, stop, progress).await,
            Self::Ranges { client, limit } => (client, limit),
        };
        let task = Arc::new(task);
        let mut gaps = Vec::new();
        let mut writer = Writer::start(run, file, task.segments.clone());
        let mut readers = JoinSet::new();
        let (tx, mut rx) = mpsc::channel::<Pending>(limit);
        let mut pending = task
            .segments
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, s)| Some(s.committed_offset) != s.end);
        let mut sequence = 0;
        let result = async {
            loop {
                while readers.len() < limit {
                    let Some((index, row)) = pending.next() else {
                        break;
                    };
                    let client = client.clone();
                    let task = task.clone();
                    let tx = tx.clone();
                    let row = *row;

                    readers.spawn(async move {
                        (index,client.read_segment(&task,index,row,tx).await)
                    });
                }
                if readers.is_empty() {
                    return if gaps.is_empty(){Ok(())}else{Err(TransferError::Gaps(gaps))};
                }
                tokio::select! {
                    biased;
                    _=&mut stop=>return Err(TransferError::Interrupted),
                    Some(done)=readers.join_next()=>{
                        let (index,result)=done.map_err(|_|WriteError::Stopped)?;
                        if let Err(e)=result{
                            if !e.transient() || matches!(e,TransferError::Throttled(_)){return Err(e)}
                            gaps.push(index);
                        }
                    },
                    Some(block)=rx.recv()=>{
                        // 各段独立读取，在汇入同一写队列时才能确定跨段的提交顺序。
                        sequence+=1;
                        let pos=Position{run,sequence,segment:block.segment,offset:block.offset};
                        let receipt=writer.enqueue(pos,block.data).await?;
                        // 调度器和分段读取者共用同一份成功回执，重试起点才会与已写进度一致。
                        let written=receipt.await.map_err(|_|WriteError::Stopped)??;
                        progress(written);
                        let _=block.ack.send(written.offset);
                    }
                }
            }
        }
        .await;
        readers.shutdown().await;
        let mut drain = writer.drain().await?;
        let outcome = match drain.failure {
            Some(e) => Err(e.into()),
            None => result.and_then(|_| {
                drain
                    .segments
                    .finish()
                    .map_err(|_| TransferError::InvalidResponse)
            }),
        };
        Ok(TransferReport {
            run,
            segments: drain.segments,
            outcome,
        })
    }
}

impl HttpClient {
    async fn read_segment(
        &self,
        task: &TaskRecord,
        index: usize,
        row: rainfall_domain::Segment,
        tx: mpsc::Sender<Pending>,
    ) -> Result<(), TransferError> {
        let url = Url::parse(task.final_url.as_deref().ok_or(TransferError::Restart)?)
            .map_err(|_| TransferError::InvalidUrl)?;
        let token = task.validator.as_deref().ok_or(TransferError::Restart)?;
        let total = task.segments.total().ok_or(TransferError::Restart)?;
        let end = row.end.ok_or(TransferError::Restart)?;
        let mut offset = row.committed_offset;

        let mut reprobed = false;
        loop {
            let result = async {
                let mut response = self
                    .range_request(&task.url, &url, token, total, offset, end)
                    .await?;
                while let Some(chunk) = timeout(IDLE, response.chunk())
                    .await
                    .map_err(|_| TransferError::Timeout)??
                {
                    if chunk.len() as i64 > end - offset {
                        return Err(TransferError::InvalidResponse);
                    }
                    let mut rest = &chunk[..];
                    while !rest.is_empty() {
                        let n = self
                            .limiter()
                            .grant(task.id, rest.len().min(MAX_BLOCK))
                            .await?;
                        let (data, tail) = rest.split_at(n);
                        rest = tail;
                        let (ack, receipt) = oneshot::channel();
                        tx.send(Pending {
                            segment: index,
                            offset,
                            data: data.into(),
                            ack,
                        })
                        .await
                        .map_err(|_| WriteError::Stopped)?;
                        offset = receipt.await.map_err(|_| WriteError::Stopped)?;
                    }
                }
                if offset != end {
                    return Err(TransferError::Incomplete);
                }
                Ok(())
            }
            .await;
            let Err(error) = result else { return Ok(()) };
            if offset >= end {
                return Err(error);
            }
            if matches!(
                error,
                TransferError::Status(StatusCode::RANGE_NOT_SATISFIABLE)
            ) {
                if reprobed {
                    return Err(TransferError::Restart);
                }
                reprobed = true;
                let p = self.probe(&task.url).await?.ok_or(TransferError::Restart)?;
                let copy = task.clone();
                if p.url != url
                    || p.total != total
                    || p.token != token
                    || tokio::task::spawn_blocking(move || crate::target::verify(&copy))
                        .await
                        .map_err(|_| WriteError::Stopped)?
                        .is_err()
                {
                    return Err(TransferError::Restart);
                }
                continue;
            }
            return Err(error);
        }
    }
}
