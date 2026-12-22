use metaclean_core::outcome::{CleanOutcome, CleanRequest, FailureKind, ProcessingStatus};
use metaclean_core::pipeline::{CancellationToken, Pipeline, PipelineConfig};
use std::path::PathBuf;

fn request_for(index: usize) -> CleanRequest
{
    CleanRequest {
        path: PathBuf::from(format!("batch/item_{}.jpg", index)),
        preserve_orientation: true,
        preserve_color_profile: true,
        preserve_resolution: true,
        preserve_timestamps: true,
        save_as_copy: true,
        remove_xattrs: false,
    }
}

fn synthetic_cleaner(request: &CleanRequest) -> CleanOutcome
{
    let name = request.path.to_string_lossy().to_string();
    let numeric: usize = name.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    if numeric.is_multiple_of(17)
    {
        return CleanOutcome::error(request.path.clone(), 1024, FailureKind::Write, "simulated write failure".to_string());
    }
    let mut outcome = CleanOutcome::pending(request.path.clone(), 1024);
    outcome.status = ProcessingStatus::Complete;
    outcome
}

#[test]
fn deterministic_batch_reports_every_file_and_survives_failures()
{
    let pipeline = Pipeline::new(PipelineConfig { worker_count: 4 });
    let requests: Vec<CleanRequest> = (0..60).map(request_for).collect();
    let outcomes = pipeline.run(requests, synthetic_cleaner, |_| {}, CancellationToken::new());
    assert_eq!(outcomes.len(), 60);
    let failures = outcomes.iter().filter(|outcome| outcome.status == ProcessingStatus::Error).count();
    assert_eq!(failures, 4);
    let completed = outcomes.iter().filter(|outcome| outcome.status == ProcessingStatus::Complete).count();
    assert_eq!(completed, 56);
    for (index, outcome) in outcomes.iter().enumerate()
    {
        assert_eq!(outcome.path, request_for(index).path);
    }
}

#[test]
fn randomized_batches_keep_one_outcome_per_input()
{
    let pipeline = Pipeline::new(PipelineConfig { worker_count: 8 });
    for round in 0..12usize
    {
        let count = 1 + (round * 37) % 200;
        let requests: Vec<CleanRequest> = (0..count).map(|index| request_for(index + round * 1000)).collect();
        let outcomes = pipeline.run(requests.clone(), synthetic_cleaner, |_| {}, CancellationToken::new());
        assert_eq!(outcomes.len(), count);
        let mut expected: Vec<_> = requests.iter().map(|request| request.path.clone()).collect();
        let mut actual: Vec<_> = outcomes.iter().map(|outcome| outcome.path.clone()).collect();
        expected.sort_by_key(|path| path.to_string_lossy().to_string());
        actual.sort_by_key(|path| path.to_string_lossy().to_string());
        assert_eq!(actual, expected);
        assert!(outcomes.iter().all(|outcome| outcome.is_terminal()));
    }
}

#[test]
fn cancelled_pipeline_returns_no_partial_results()
{
    let pipeline = Pipeline::new(PipelineConfig { worker_count: 2 });
    let requests: Vec<CleanRequest> = (0..10).map(request_for).collect();
    let token = CancellationToken::new();
    token.cancel();
    let outcomes = pipeline.run(requests, synthetic_cleaner, |_| {}, token);
    assert!(outcomes.is_empty());
}
