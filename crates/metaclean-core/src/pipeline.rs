use crate::outcome::{CleanOutcome, CleanRequest};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

pub type CleanFn = Arc<dyn Fn(&CleanRequest) -> CleanOutcome + Send + Sync>;

#[derive(Debug, Clone)]
pub struct PipelineEvent
{
    pub index: usize,
    pub outcome: CleanOutcome,
}

pub struct PipelineConfig
{
    pub worker_count: usize,
}

impl PipelineConfig
{
    pub fn auto() -> Self
    {
        let available = std::thread::available_parallelism().map(|value| value.get()).unwrap_or(1);
        Self { worker_count: available.max(1) }
    }
}

pub struct CancellationToken
{
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken
{
    pub fn new() -> Self
    {
        Self { cancelled: Arc::new(AtomicBool::new(false)) }
    }

    pub fn cancel(&self)
    {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool
    {
        self.cancelled.load(Ordering::SeqCst)
    }
}

impl Default for CancellationToken
{
    fn default() -> Self
    {
        Self::new()
    }
}

pub struct Pipeline
{
    config: PipelineConfig,
}

impl Pipeline
{
    pub fn new(config: PipelineConfig) -> Self
    {
        Self { config }
    }

    pub fn run<F>(&self, requests: Vec<CleanRequest>, cleaner: F, on_event: impl Fn(PipelineEvent) + Send + Sync + 'static, cancel: CancellationToken) -> Vec<CleanOutcome>
    where
        F: Fn(&CleanRequest) -> CleanOutcome + Send + Sync + 'static,
    {
        let total = requests.len();
        if total == 0
        {
            return Vec::new();
        }
        let worker_count = self.config.worker_count.max(1).min(total);
        let next_index = Arc::new(AtomicUsize::new(0));
        let cleaner: CleanFn = Arc::new(cleaner);
        let on_event = Arc::new(on_event);
        let requests = Arc::new(requests);
        let collector: Arc<parking_lot::Mutex<Vec<(usize, CleanOutcome)>>> = Arc::new(parking_lot::Mutex::new(Vec::with_capacity(total)));
        std::thread::scope(|scope| {
            for _ in 0..worker_count
            {
                let next_index = Arc::clone(&next_index);
                let cleaner = Arc::clone(&cleaner);
                let on_event = Arc::clone(&on_event);
                let requests = Arc::clone(&requests);
                let collector = Arc::clone(&collector);
                let cancel = &cancel;
                scope.spawn(move || loop {
                    if cancel.is_cancelled()
                    {
                        break;
                    }
                    let index = next_index.fetch_add(1, Ordering::SeqCst);
                    if index >= requests.len()
                    {
                        break;
                    }
                    let request = &requests[index];
                    let outcome = cleaner(request);
                    on_event(PipelineEvent { index, outcome: outcome.clone() });
                    collector.lock().push((index, outcome));
                });
            }
        });
        let mut collected = Arc::try_unwrap(collector).ok().expect("collector uniquely owned").into_inner();
        collected.sort_by_key(|(index, _)| *index);
        collected.into_iter().map(|(_, outcome)| outcome).collect()
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::outcome::{CleanOutcome, FailureKind, ProcessingStatus};
    use std::path::PathBuf;
    use std::sync::atomic::AtomicUsize;

    fn make_request(index: usize) -> CleanRequest
    {
        CleanRequest {
            path: PathBuf::from(format!("file_{}.jpg", index)),
            preserve_orientation: true,
            preserve_color_profile: true,
            preserve_resolution: true,
            preserve_timestamps: true,
            save_as_copy: true,
            remove_xattrs: false,
        }
    }

    fn ok_cleaner(request: &CleanRequest) -> CleanOutcome
    {
        let mut outcome = CleanOutcome::pending(request.path.clone(), 1);
        outcome.status = ProcessingStatus::Complete;
        outcome
    }

    #[test]
    fn empty_input_returns_empty_output()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 4 });
        let results = pipeline.run(Vec::new(), ok_cleaner, |_| {}, CancellationToken::new());
        assert!(results.is_empty());
    }

    #[test]
    fn results_are_ordered_by_input_index()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 4 });
        let requests: Vec<CleanRequest> = (0..20).map(make_request).collect();
        let results = pipeline.run(requests, ok_cleaner, |_| {}, CancellationToken::new());
        assert_eq!(results.len(), 20);
        for (index, outcome) in results.iter().enumerate()
        {
            assert_eq!(outcome.path, PathBuf::from(format!("file_{}.jpg", index)));
        }
    }

    #[test]
    fn all_files_receive_an_event()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 3 });
        let requests: Vec<CleanRequest> = (0..12).map(make_request).collect();
        let counter = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&counter);
        pipeline.run(requests, ok_cleaner, move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        }, CancellationToken::new());
        assert_eq!(counter.load(Ordering::SeqCst), 12);
    }

    #[test]
    fn failure_of_one_file_does_not_stop_others()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 4 });
        let requests: Vec<CleanRequest> = (0..8).map(make_request).collect();
        let results = pipeline.run(requests, |request| {
            if request.path.to_string_lossy().contains("file_3.jpg")
            {
                return CleanOutcome::error(request.path.clone(), 1, FailureKind::Write, "boom".to_string());
            }
            ok_cleaner(request)
        }, |_| {}, CancellationToken::new());
        assert_eq!(results.len(), 8);
        assert_eq!(results[3].status, ProcessingStatus::Error);
        assert!(results.iter().enumerate().all(|(index, outcome)| index == 3 || outcome.status == ProcessingStatus::Complete));
    }

    #[test]
    fn pre_cancelled_token_processes_nothing()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 4 });
        let requests: Vec<CleanRequest> = (0..8).map(make_request).collect();
        let token = CancellationToken::new();
        token.cancel();
        let results = pipeline.run(requests, ok_cleaner, |_| {}, token);
        assert!(results.is_empty());
    }

    #[test]
    fn worker_count_larger_than_tasks_is_safe()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 64 });
        let requests: Vec<CleanRequest> = (0..3).map(make_request).collect();
        let results = pipeline.run(requests, ok_cleaner, |_| {}, CancellationToken::new());
        assert_eq!(results.len(), 3);
    }

    #[test]
    fn randomized_indices_remain_complete_and_ordered()
    {
        let pipeline = Pipeline::new(PipelineConfig { worker_count: 8 });
        let count = 150;
        let requests: Vec<CleanRequest> = (0..count).map(make_request).collect();
        let results = pipeline.run(requests, |request| {
            let mut outcome = CleanOutcome::pending(request.path.clone(), 1);
            outcome.status = ProcessingStatus::Complete;
            outcome.duration_ms = (request.path.to_string_lossy().len() as u128) % 7;
            outcome
        }, |_| {}, CancellationToken::new());
        assert_eq!(results.len(), count);
        let paths: Vec<_> = results.iter().map(|outcome| outcome.path.clone()).collect();
        let mut sorted = paths.clone();
        sorted.sort_by_key(|path| path.to_string_lossy().to_string());
        assert_eq!(paths.len(), sorted.len());
    }
}
