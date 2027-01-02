//! The entry tests are themselves tested: a check that a right answer fails, or that idleness passes, would rank models by chance.
use rca_ladder::entry::{directory, entry_results};
use rca_ladder::table::JOB_TYPES;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn cases(job: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/entry-tests").join(directory(job));
    let found = fs::read_dir(&root).unwrap_or_else(|e| panic!("{}: {e}", root.display()));
    found.map(|entry| entry.unwrap().path()).filter(|path| path.is_dir()).collect()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// What the case's check says of the files as they were sent, with `answer` laid over them.
fn checked(case: &Path, answer: Option<&Path>) -> (bool, String) {
    let at = std::env::temp_dir().join(format!("entry-{}-{}-{}", std::process::id(), case.file_name().unwrap().to_string_lossy(), answer.is_some()));
    for from in [Some(case.join("files")), answer.map(Path::to_path_buf), Some(case.join("hidden"))].into_iter().flatten() {
        copy(&from, &at);
    }
    fs::copy(case.parent().unwrap().parent().unwrap().join("kit.mts"), at.join("kit.mts")).unwrap();
    let out = Command::new("node").arg("check.mts").current_dir(&at).output().expect("node runs");
    fs::remove_dir_all(&at).unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn given_every_job_type_when_its_cases_are_checked_then_their_own_answer_passes_and_doing_nothing_does_not() {
    std::thread::scope(|scope| {
        for job in JOB_TYPES {
            let cases = cases(job);
            assert!(cases.len() >= 2, "{job} has {} cases", cases.len());
            for case in cases {
                scope.spawn(move || {
                    // When the case's own answer is checked, then it passes
                    let (passes, said) = checked(&case, Some(&case.join("solution")));
                    assert!(passes, "{}: its own answer fails: {said}", case.display());

                    // And when nothing was done, then it fails and says why
                    let (passes, said) = checked(&case, None);
                    assert!(!passes && !said.trim().is_empty(), "{}: doing nothing passes", case.display());
                });
            }
        }
    });
}

#[test]
fn given_the_recorded_results_when_read_then_each_names_a_provider_and_only_known_job_types() {
    for (model, result) in entry_results() {
        assert!(model.contains('/'), "{model}");
        for job in result.passed.iter().chain(result.failed.keys()) {
            assert!(JOB_TYPES.contains(&job.as_str()), "{model}: {job}");
        }
        assert!(result.failed.keys().all(|job| !result.passed.contains(job)), "{model} both passed and failed");
    }
}
