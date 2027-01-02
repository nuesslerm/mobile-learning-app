//! Which jobs a run starts. Targets share a job unless they wait for a different build; within that they are packed by time, a package's
//! targets together when they fit.
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// What a `tests` job spends before its first target.
const SETUP_S: u64 = 90;
/// The work one `tests` job carries, so that it ends in about five minutes. A job that takes longer to set up carries that much less.
pub const WORK_S: u64 = 210;
/// More jobs than this at once wait for a runner.
pub const AT_ONCE: usize = 40;
/// What a target no run has measured is priced at.
pub const UNMEASURED_S: u64 = 30;
/// The machine has four cores and most targets use more than one, so side by side they take half their time.
const SIDE_BY_SIDE: u64 = 2;
/// The seconds a job spends to install each tool.
const INSTALL_S: [(&str, u64); 7] = [("references", 56), ("browser", 20), ("rust", 15), ("backup", 15), ("opencode", 10), ("java", 5), ("ffmpeg", 5)];

/// The jobs of the workflow that run targets, each by what has to be built before it.
pub struct Group {
    pub name: &'static str,
    pub after: Option<&'static str>,
    /// What its job spends before its first target: a browser or Android job also starts the backends.
    setup_s: u64,
    /// There is one device, so all its targets are one job's.
    single: bool,
}

pub const GROUPS: [Group; 3] = [
    Group { name: "tests", after: None, setup_s: SETUP_S, single: false },
    Group { name: "browser", after: Some("web-export"), setup_s: 175, single: false },
    Group { name: "android", after: Some("eas-update"), setup_s: 190, single: true },
];

/// A target that has to run.
#[derive(Clone, Debug)]
pub struct Work {
    pub id: String,
    pub package: String,
    pub after: Option<String>,
    pub tools: BTreeSet<String>,
    /// Nothing else runs beside it on the machine.
    pub alone: bool,
    pub seconds: u64,
}

impl Work {
    fn load(&self) -> u64 {
        if self.alone { self.seconds } else { self.seconds.div_ceil(SIDE_BY_SIDE) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// As GitHub shows it: `tests 3/36`.
    pub name: String,
    pub group: String,
    pub tools: BTreeSet<String>,
    pub targets: Vec<String>,
    /// What it is expected to take after setup.
    pub seconds: u64,
}

/// Targets that stay together.
#[derive(Clone, Default)]
struct Bin<'a> {
    targets: Vec<&'a Work>,
    tools: BTreeSet<&'a str>,
    work_s: u64,
}

impl<'a> Bin<'a> {
    fn of(work: &'a Work) -> Self {
        Bin { targets: vec![work], tools: work.tools.iter().map(String::as_str).collect(), work_s: work.load() }
    }

    fn seconds(&self) -> u64 {
        self.work_s + install_s(self.tools.iter().copied())
    }

    fn with(&self, other: &Bin<'a>) -> Bin<'a> {
        let mut both = self.clone();
        both.targets.extend(&other.targets);
        both.tools.extend(&other.tools);
        both.work_s += other.work_s;
        both
    }

    fn first(&self) -> &str {
        self.targets.first().map_or("", |work| work.id.as_str())
    }
}

/// The seconds a job spends to install these tools.
pub fn install_s<'a>(tools: impl Iterator<Item = &'a str>) -> u64 {
    tools.map(|tool| INSTALL_S.iter().find(|(name, _)| *name == tool).map_or(0, |(_, seconds)| *seconds)).sum()
}

/// The longest first, each into the job that has to install the least for it and is then the fullest. One that fits nowhere starts a job.
fn pack<'a>(mut pieces: Vec<Bin<'a>>, budget_s: u64) -> Vec<Bin<'a>> {
    pieces.sort_by(|a, b| (Reverse(a.work_s), a.first()).cmp(&(Reverse(b.work_s), b.first())));
    let mut jobs: Vec<Bin> = Vec::new();
    for piece in pieces {
        let best = jobs
            .iter()
            .enumerate()
            .map(|(at, job)| (at, job.with(&piece), job.seconds()))
            .filter(|(_, both, _)| both.seconds() <= budget_s)
            .min_by_key(|(_, both, before)| (both.seconds() - before - piece.work_s, Reverse(both.seconds())));
        match best {
            Some((at, both, _)) => jobs[at] = both,
            None => jobs.push(piece),
        }
    }
    jobs
}

fn group_jobs<'a>(group: &Group, work: &[&'a Work], budget_s: u64) -> Vec<Bin<'a>> {
    if group.single {
        return pack(work.iter().map(|work| Bin::of(work)).collect(), u64::MAX);
    }
    let mut packages: BTreeMap<&str, Vec<Bin>> = BTreeMap::new();
    for target in work {
        packages.entry(&target.package).or_default().push(Bin::of(target));
    }
    let budget_s = (budget_s + SETUP_S).saturating_sub(group.setup_s);
    pack(packages.into_values().flat_map(|targets| pack(targets, budget_s)).collect(), budget_s)
}

/// The jobs of a run, or the targets that wait for a build no job makes or need a tool no job installs.
pub fn group(work: &[Work]) -> Result<Vec<Job>, String> {
    let known: BTreeSet<Option<&str>> = GROUPS.iter().map(|group| group.after).collect();
    let stray: Vec<String> = work.iter().filter(|w| !known.contains(&w.after.as_deref())).map(|w| format!("{} waits for {}", w.id, w.after.as_deref().unwrap_or_default())).collect();
    if !stray.is_empty() {
        return Err(format!("no job of the workflow runs after that build: {}", stray.join(", ")));
    }
    let installed = |tool: &str| INSTALL_S.iter().any(|(name, _)| *name == tool);
    let unknown: Vec<String> = work.iter().flat_map(|w| w.tools.iter().filter(|tool| !installed(tool)).map(move |tool| format!("{} needs {tool}", w.id))).collect();
    if !unknown.is_empty() {
        return Err(format!("no job of the workflow installs that tool: {}", unknown.join(", ")));
    }
    let groups: Vec<(&Group, Vec<&Work>)> = GROUPS.iter().map(|group| (group, work.iter().filter(|w| w.after.as_deref() == group.after).collect::<Vec<_>>())).filter(|(_, work)| !work.is_empty()).collect();
    // a build other jobs wait for has a job of its own
    let at_most = AT_ONCE - groups.iter().filter(|(group, _)| group.after.is_some()).count();
    let mut budget_s = WORK_S;
    loop {
        let packed: Vec<(&Group, Vec<Bin>)> = groups.iter().map(|(group, work)| (*group, group_jobs(group, work, budget_s))).collect();
        if packed.iter().map(|(_, jobs)| jobs.len()).sum::<usize>() <= at_most {
            return Ok(packed.into_iter().flat_map(|(group, jobs)| named(group, &jobs)).collect());
        }
        budget_s += budget_s / 16;
    }
}

fn named(group: &Group, jobs: &[Bin]) -> Vec<Job> {
    jobs.iter()
        .enumerate()
        .map(|(at, job)| Job {
            name: format!("{} {}/{}", group.name, at + 1, jobs.len()),
            group: group.name.into(),
            tools: job.tools.iter().map(|tool| tool.to_string()).collect(),
            targets: job.targets.iter().map(|work| work.id.clone()).collect(),
            seconds: job.seconds(),
        })
        .collect()
}

/// The middle of what each target took in the runs that ran it, from `(target, milliseconds)`.
pub fn typical_s(runs: impl IntoIterator<Item = (String, i64)>) -> BTreeMap<String, u64> {
    let mut each: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (target, ms) in runs {
        each.entry(target).or_default().extend(u64::try_from(ms).ok().filter(|ms| *ms > 0));
    }
    each.into_iter()
        .filter(|(_, ms)| !ms.is_empty())
        .map(|(target, mut ms)| {
            ms.sort_unstable();
            (target, ms[ms.len() / 2].div_ceil(1000))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(id: &str, seconds: u64) -> Work {
        Work { id: id.into(), package: id.split(':').next().unwrap().into(), after: None, tools: BTreeSet::new(), alone: false, seconds }
    }

    fn with_tools(id: &str, seconds: u64, tools: &[&str]) -> Work {
        Work { tools: tools.iter().map(|tool| tool.to_string()).collect(), ..work(id, seconds) }
    }

    fn after(id: &str, seconds: u64, build: &str) -> Work {
        Work { after: Some(build.into()), alone: true, ..work(id, seconds) }
    }

    fn targets(jobs: &[Job]) -> Vec<Vec<&str>> {
        jobs.iter().map(|job| job.targets.iter().map(String::as_str).collect()).collect()
    }

    #[test]
    fn given_small_packages_when_grouped_then_they_share_one_job_whatever_kind_of_test_they_are() {
        // Given a lint, a unit and an integration test of three packages, a minute in all
        let mut alone = work("c:integration", 20);
        alone.alone = true;
        // When they are grouped
        let jobs = group(&[work("a:lint", 10), work("b:unit", 30), alone]).unwrap();
        // Then one job runs all three: 5 s and 15 s side by side, and 20 s alone
        assert_eq!((jobs.len(), jobs[0].name.as_str(), jobs[0].seconds), (1, "tests 1/1", 40));
    }

    #[test]
    fn given_a_package_that_fits_a_job_when_grouped_then_its_targets_stay_together_and_a_bigger_one_is_split() {
        // Given a package of 200 s, one of 1,000 s in ten targets and one of 300 s
        let mut all: Vec<Work> = (0..10).map(|n| work(&format!("big:flow-{n}"), 100)).collect();
        all.extend([work("small:lint", 100), work("small:unit", 100), work("mid:unit", 300)]);
        // When they are grouped
        let jobs = group(&all).unwrap();
        // Then the small package is in one job, the big one in three, and no job is over its budget
        let with = |package: &str| jobs.iter().filter(|job| job.targets.iter().any(|id| id.starts_with(package))).count();
        assert_eq!((with("small:"), with("mid:"), with("big:")), (1, 1, 3), "{:?}", targets(&jobs));
        assert!(jobs.iter().all(|job| job.seconds <= WORK_S), "{jobs:?}");
        assert_eq!(jobs.iter().map(|job| job.targets.len()).sum::<usize>(), all.len());
    }

    #[test]
    fn given_targets_that_need_the_same_tool_when_grouped_then_they_share_the_jobs_that_install_it() {
        // Given four packages that fill two jobs, two of which need the reference trees
        let all = [with_tools("a:flow", 150, &["references"]), with_tools("b:flow", 148, &["references"]), work("c:flow", 200), work("d:flow", 198)];
        // When they are grouped, then one job installs the trees, not two
        let jobs = group(&all).unwrap();
        assert_eq!(jobs.iter().filter(|job| job.tools.contains("references")).count(), 1, "{:?}", targets(&jobs));
        assert_eq!(jobs.len(), 2);
    }

    #[test]
    fn given_targets_that_wait_for_a_build_when_grouped_then_each_build_has_its_own_jobs_and_the_one_device_one_job() {
        // Given browser tests of 400 s, Android tests of 600 s and a unit test
        let all = [after("e2e-a:e2e-browser", 200, "web-export"), after("e2e-b:e2e-browser", 200, "web-export"), after("e2e-a:e2e-android", 300, "eas-update"), after("e2e-b:e2e-android", 300, "eas-update"), work("a:unit", 10)];
        // When they are grouped, then the browser tests split and the device takes both of its tests
        let jobs = group(&all).unwrap();
        assert_eq!(jobs.iter().map(|job| job.name.as_str()).collect::<Vec<_>>(), ["tests 1/1", "browser 1/2", "browser 2/2", "android 1/1"]);
    }

    #[test]
    fn given_browser_tests_beside_other_tests_when_grouped_then_their_jobs_carry_less_so_that_all_end_together() {
        // Given 420 s of browser tests and as much of other tests, none beside another
        let all: Vec<Work> = (0..14).flat_map(|n| [after(&format!("e2e-{n}:e2e-browser"), 30, "web-export"), Work { alone: true, ..work(&format!("p{n}:flow"), 30) }]).collect();
        // When they are grouped
        let jobs = group(&all).unwrap();
        // Then a browser job, which takes 85 s longer to set up, carries that much less
        let longest = |group: &str| jobs.iter().filter(|job| job.group == group).map(|job| job.seconds).max().unwrap();
        assert_eq!((longest("tests"), longest("browser")), (210, 120), "{jobs:?}");
    }

    #[test]
    fn given_more_work_than_forty_jobs_carry_when_grouped_then_the_jobs_get_longer_instead_of_more() {
        // Given 100 packages of 400 s
        let all: Vec<Work> = (0..100).map(|n| work(&format!("p{n:03}:flow"), 400)).collect();
        // When they are grouped, then at most forty jobs share them about evenly
        let jobs = group(&all).unwrap();
        assert!(jobs.len() <= AT_ONCE, "{}", jobs.len());
        assert!(jobs.iter().map(|job| job.targets.len()).max().unwrap() <= 4, "{:?}", targets(&jobs));
    }

    #[test]
    fn given_the_same_targets_in_another_order_when_grouped_then_the_jobs_are_the_same() {
        // Given twenty targets of a few packages
        let mut all: Vec<Work> = (0..20).map(|n| with_tools(&format!("p{}:t{n}", n % 7), 40 + n % 3, if n % 2 == 0 { &["rust"] } else { &[] })).collect();
        let first = group(&all).unwrap();
        // When they are listed the other way round, then nothing changes
        all.reverse();
        assert_eq!(group(&all).unwrap(), first);
    }

    #[test]
    fn given_a_target_that_waits_for_a_build_no_job_makes_when_grouped_then_it_is_named() {
        // Given a target after a build the workflow does not have, when it is grouped, then planning fails and says which
        let error = group(&[after("x:e2e", 1, "watch-app")]).unwrap_err();
        assert!(error.contains("x:e2e waits for watch-app"), "{error}");
        assert_eq!(group(&[]).unwrap(), []);
    }

    #[test]
    fn given_a_target_that_needs_a_tool_no_job_installs_when_grouped_then_it_is_named() {
        // Given a target with a tool every job can install and one with a tool none can
        // When they are grouped, then planning fails and names the second with its tool
        let error = group(&[with_tools("a:flow", 1, &["rust"]), with_tools("b:flow", 1, &["rust", "watchman"])]).unwrap_err();
        assert_eq!(error, "no job of the workflow installs that tool: b:flow needs watchman");
    }

    #[test]
    fn given_the_runs_of_a_target_when_priced_then_the_middle_one_counts_and_a_run_of_no_time_does_not() {
        // Given one target measured three times, one of them slow, and one that took no time
        let runs = [("a:unit", 9_100), ("a:unit", 90_000), ("a:unit", 8_000), ("b:lint", 0)].map(|(id, ms)| (id.to_string(), ms));
        // When they are priced, then the middle run is the price and the other target has none
        assert_eq!(typical_s(runs), BTreeMap::from([("a:unit".to_string(), 10)]));
    }
}
