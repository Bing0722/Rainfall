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

/// 0 字节首次探测时哪些镜像错误允许安全回退到下一个候选源或原始源站。
fn can_fallback_mirror(error: &TransferError) -> bool {
    match error {
        TransferError::Timeout
        | TransferError::Network(_)
        | TransferError::InvalidResponse
        | TransferError::TooManyRedirects
        | TransferError::Throttled(_) => true,
        TransferError::Status(s) => {
            matches!(s.as_u16(), 403 | 404 | 410 | 429 | 500..=599)
        }
        _ => false,
    }
}

impl HttpClient {
    pub(crate) async fn prepare(
        &self,
        t: &mut TaskRecord,
        limit: u8,
    ) -> Result<(Prepared, String, String), TransferError> {
        let policy = self.network_policy();
        let planner = SegmentPlanner::new(limit);

        // 铁律：已有本地断点文件（>0 字节续传路径）严格锁定原有源站，绝不静默跨源切换镜像。
        if t.path.is_some() {
            let source = t.active_source_url().to_owned();
            let proof = self.probe_routed(&source, t.route_override).await?;
            let p = proof.ok_or(TransferError::Restart)?;
            if t.final_url.as_deref() != Some(p.url.as_str())
                || t.validator.as_ref() != Some(&p.token)
                || t.segments.total() != Some(p.total)
                || t.segments.downloaded() >= p.total
            {
                return Err(TransferError::Restart);
            }
            tracing::info!(name:"resume_validated",target:"app.engine.resume",task_id=t.id,generation=t.generation,bytes=t.segments.downloaded());
            let existing_mirror = t.route.as_ref().and_then(|r| r.mirror_name.clone());
            let existing_fallback = t.route.as_ref().is_some_and(|r| r.mirror_fallback);
            let candidate = routing::RouteCandidate {
                url: Url::parse(&source).map_err(|_| TransferError::InvalidUrl)?,
                mirror_name: existing_mirror,
            };
            t.route = Some(policy.build_trace(&candidate, &p.url, &p.hop, existing_fallback));
            t.final_url = Some(p.url.to_string());
            t.validator = Some(p.token);
            let tail = p
                .url
                .path()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            let disposition = p
                .headers
                .get(header::CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            return Ok((
                Prepared::Ranges {
                    client: self.clone(),
                    limit: limit.clamp(1, 6) as usize,
                },
                disposition,
                tail,
            ));
        }

        // 0 字节新任务 / 重新下载：按优先级依次尝试已启用镜像，镜像探测失败自动回退下一候选直至原站。
        let origin = Url::parse(&t.url).map_err(|_| TransferError::InvalidUrl)?;
        let candidates = policy.resolve_candidates(&origin, t.route_override);
        let mut mirror_fallback = false;
        let mut last_error = TransferError::InvalidUrl;

        for candidate in candidates {
            let is_mirror = candidate.mirror_name.is_some();
            match self
                .prepare_fresh_candidate(t, &planner, limit, &policy, &candidate, mirror_fallback)
                .await
            {
                Ok(ready) => return Ok(ready),
                Err(err) if is_mirror && can_fallback_mirror(&err) => {
                    // 镜像名可由用户填写，原始错误也可能含签名地址。
                    tracing::warn!(name:"mirror_fallback",target:"app.probe",task_id=t.id,generation=t.generation);
                    mirror_fallback = true;
                    last_error = err;
                }
                Err(err) => return Err(err),
            }
        }
        Err(last_error)
    }

    async fn prepare_fresh_candidate(
        &self,
        t: &mut TaskRecord,
        planner: &SegmentPlanner,
        limit: u8,
        policy: &NetworkPolicy,
        candidate: &routing::RouteCandidate,
        mirror_fallback: bool,
    ) -> Result<(Prepared, String, String), TransferError> {
        let address = candidate.url.as_str();
        let proof = self.probe_routed(address, t.route_override).await?;
        let planned = if let Some(p) = &proof {
            Some(
                planner
                    .plan(Some(p.total), true, true)
                    .map_err(|_| TransferError::InvalidResponse)?,
            )
        } else {
            None
        };
        let (prepared, url, headers, hop, segments, validator) = if let Some(segments) = planned
            && segments.rows().len() > 1
        {
            let p = proof.ok_or(TransferError::Restart)?;
            (
                Prepared::Ranges {
                    client: self.clone(),
                    limit: limit.clamp(1, 6) as usize,
                },
                p.url,
                p.headers,
                p.hop,
                segments,
                Some(p.token),
            )
        } else {
            let (full, hop) = self
                .single_with_proof_routed(address, None, proof, t.route_override)
                .await?;
            let segments = planner
                .plan(full.total(), false, false)
                .map_err(|_| TransferError::InvalidResponse)?;
            let url = full.final_url().clone();
            let headers = full.headers().clone();
            let validator = full.validator().map(str::to_owned);
            (
                Prepared::Single(full),
                url,
                headers,
                hop,
                segments,
                validator,
            )
        };

        t.segments = segments;
        t.final_url = Some(url.to_string());
        t.validator = validator;
        t.route = Some(policy.build_trace(candidate, &url, &hop, mirror_fallback));
        let tail = url.path().rsplit('/').next().unwrap_or_default().to_owned();
        let disposition = headers
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        Ok((prepared, disposition, tail))
    }
}

const MIB: i64 = 1024 * 1024;
const INITIAL: i64 = 8 * MIB;

/// 按实际写入吞吐估算下一窗口，避免高速链路频繁握手或慢速链路长期独占槽位。
fn window_size(bytes: i64, elapsed: Duration) -> i64 {
    let millis = elapsed.as_millis().max(1);
    ((bytes as u128 * 4000 / millis).clamp(INITIAL as u128, (64 * MIB) as u128)) as i64
}

fn window_end(start: i64, end: i64, size: i64) -> i64 {
    let next = start.saturating_add(size);
    if end - next < 2 * MIB { end } else { next }
}

/// 只调整后续请求的准入，不撤销已在读取或等待写入的请求。
struct Concurrency {
    ceiling: usize,
    current: usize,
    successes: u8,
}

impl Concurrency {
    fn new(ceiling: usize, retries: u8) -> Self {
        let current = ceiling.checked_shr(u32::from(retries)).unwrap_or(0).max(1);
        Self {
            ceiling,
            current,
            successes: 0,
        }
    }

    fn observe(&mut self, success: bool) {
        if !success {
            self.current = (self.current / 2).max(1);
            self.successes = 0;
        } else {
            self.successes += 1;
            if self.successes == 2 {
                self.current = (self.current + 1).min(self.ceiling);
                self.successes = 0;
            }
        }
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
        meter: Arc<Meter>,
        mut stop: oneshot::Receiver<()>,
        mut progress: impl FnMut(Position),
    ) -> Result<TransferReport, TransferError> {
        let (client, limit) = match self {
            Self::Single(full) => {
                return full.save_metered(run, file, stop, progress, &meter).await;
            }
            Self::Ranges { client, limit } => (client, limit),
        };
        let task = Arc::new(task);
        let mut concurrency = Concurrency::new(limit, task.retries);
        let mut gaps = Vec::new();
        let mut writer = Writer::start(run, file, task.segments.clone());
        let mut readers = JoinSet::new();
        let (tx, mut rx) = mpsc::channel::<Pending>(limit);
        let mut pending = task
            .segments
            .rows()
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, s)| Some(s.committed_offset) != s.end)
            .map(|(index, row)| (index, row, INITIAL))
            .collect::<std::collections::VecDeque<_>>();
        let mut sequence = 0;
        let result = async {
            loop {
                while readers.len() < concurrency.current {
                    let Some((index, mut row, size)) = pending.pop_front() else {
                        break;
                    };
                    let client = client.clone();
                    let task = task.clone();
                    let tx = tx.clone();
                    let meter=meter.clone();
                    let end=row.end.ok_or(TransferError::Restart)?;
                    let next=window_end(row.committed_offset,end,size);
                    let mut window=row;
                    window.end=Some(next);
                    readers.spawn(async move {
                        let started=std::time::Instant::now();
                        let result=client.read_segment(&task,index,window,tx,&meter).await;
                        let size=window_size(next-row.committed_offset,started.elapsed());
                        // 仅成功收到整窗写入回执后，才允许同一持久段的后续请求入队。
                        row.committed_offset=next;
                        (index,result,row,size)
                    });
                }
                if readers.is_empty() {
                    return if gaps.is_empty(){Ok(())}else{Err(TransferError::Gaps(gaps))};
                }
                tokio::select! {
                    biased;
                    _=&mut stop=>return Err(TransferError::Interrupted),
                    Some(done)=readers.join_next()=>{
                        let (index,result,row,size)=done.map_err(|_|WriteError::Stopped)?;
                        concurrency.observe(result.is_ok());
                        if let Err(e)=result{
                            if !e.transient() || matches!(e,TransferError::Throttled(_)){return Err(e)}
                            gaps.push(index);
                        } else if Some(row.committed_offset)!=row.end {
                            pending.push_back((index,row,size));
                        }
                    },
                    Some(block)=rx.recv()=>{
                        // 各段独立读取，在汇入同一写队列时才能确定跨段的提交顺序。
                        sequence+=1;
                        let pos=Position{run,sequence,segment:block.segment,offset:block.offset};
                        let receipt=writer.enqueue(pos,block.data).await?;
                        // 调度器和分段读取者共用同一份成功回执，重试起点才会与已写进度一致。
                        let written=receipt.await.map_err(|_|WriteError::Stopped)??;
                        meter.confirm(written.offset-block.offset);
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
        meter: &Meter,
    ) -> Result<(), TransferError> {
        let _reader = meter.reader();
        let url = Url::parse(task.final_url.as_deref().ok_or(TransferError::Restart)?)
            .map_err(|_| TransferError::InvalidUrl)?;
        let token = task.validator.as_deref().ok_or(TransferError::Restart)?;
        let total = task.segments.total().ok_or(TransferError::Restart)?;
        let end = row.end.ok_or(TransferError::Restart)?;
        tracing::debug!(name:"segment_started",target:"app.engine.net",task_id=task.id,generation=task.generation,segment=index);
        let mut offset = row.committed_offset;

        let source = task.active_source_url();
        let mut reprobed = false;
        loop {
            let result = async {
                meter.request();
                let headers = meter.network.start();
                let (mut response, _) = self
                    .range_request_routed(
                        source,
                        &url,
                        token,
                        total,
                        offset,
                        end,
                        task.route_override,
                    )
                    .await?;
                drop(headers);
                while let Some(chunk) = {
                    let _network = meter.network.start();
                    timeout(IDLE, response.chunk())
                        .await
                        .map_err(|_| TransferError::Timeout)??
                } {
                    if chunk.len() as i64 > end - offset {
                        return Err(TransferError::InvalidResponse);
                    }
                    let mut rest = &chunk[..];
                    while !rest.is_empty() {
                        let quota = meter.quota.start();
                        let n = self
                            .limiter()
                            .grant(task.id, rest.len().min(MAX_BLOCK))
                            .await?;
                        drop(quota);
                        let (data, tail) = rest.split_at(n);
                        rest = tail;
                        let (ack, receipt) = oneshot::channel();
                        let _write = meter.writer.start();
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
            let Err(error) = result else {
                tracing::debug!(name:"segment_completed",target:"app.engine.net",task_id=task.id,generation=task.generation,segment=index);
                return Ok(());
            };
            let status = error.status_code();
            tracing::warn!(name:"segment_interrupted",target:"app.engine.net",task_id=task.id,generation=task.generation,segment=index,status);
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
                tracing::info!(name:"range_reprobe",target:"app.engine.resume",task_id=task.id,generation=task.generation,segment=index);
                reprobed = true;
                let p = self
                    .probe_routed(source, task.route_override)
                    .await?
                    .ok_or(TransferError::Restart)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backs_off_and_recovers_within_cap() {
        let mut budget = Concurrency::new(6, 1);
        assert_eq!(budget.current, 3);
        budget.observe(true);
        budget.observe(false);
        assert_eq!(budget.current, 1);
        budget.observe(true);
        assert_eq!(budget.current, 1);
        budget.observe(true);
        assert_eq!(budget.current, 2);
        for _ in 0..100 {
            budget.observe(true);
        }
        assert_eq!(budget.current, 6);
        assert_eq!(Concurrency::new(4, u8::MAX).current, 1);
    }

    #[test]
    fn scales_windows_without_splitting_tiny_tails() {
        assert_eq!(window_size(INITIAL, Duration::ZERO), 64 * MIB);
        assert_eq!(window_size(INITIAL, Duration::from_secs(2)), 16 * MIB);
        assert_eq!(window_size(16 * MIB, Duration::from_secs(20)), INITIAL);
        assert_eq!(window_end(0, 9 * MIB, INITIAL), 9 * MIB);
        assert_eq!(window_end(0, 10 * MIB, INITIAL), INITIAL);
        assert_eq!(window_end(i64::MAX - MIB, i64::MAX, INITIAL), i64::MAX);
    }
}
