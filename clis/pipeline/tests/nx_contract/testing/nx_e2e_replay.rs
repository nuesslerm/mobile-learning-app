use crate::nx_cache::{set, ANDROID, BROWSER};
use crate::nx_rerun::warm_e2e_harnesses;
use serde_json::{json, Value};

#[test]
fn given_cached_e2e_results_when_inputs_or_run_flags_change_then_the_correct_tests_replay_or_rerun() {
    let w = warm_e2e_harnesses();

    // When a package the leetcode feature imports is patched anew (its patch hash in the lockfile), Then the tests that drive
    // leetcode run, and Tamil's, which never loads it, stays replayed
    let sonner = std::fs::read_to_string(w.path("pnpm-lock.yaml")).unwrap().lines().find(|l| l.starts_with("  sonner-native@")).unwrap().to_string();
    let repatched = format!("{}0", &sonner[..sonner.len() - 1]);
    w.with_replace("pnpm-lock.yaml", &sonner, &repatched, || {
        assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&["app-routes", "editor-typing", "voice-edit"]), set(&[])), "sonner-native patched");
    });
    // And once each file is back, every test is replayed again
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])), "every edit put back");

    // Given a test fails after its feature changed, When it is run again unchanged, Then it runs again: a failure is never replayed
    w.with_edit("frontend/mla-tamagui/features/tamil-writing/ui/TamilCourseScreen.tsx", || {
        let plan = w.e2e_plan("android");
        let (r, did) = w.run_lane("android", &plan, &[("FAIL_TEST", "tamil-native")]);
        assert_eq!((r.exit_code, did), (1, set(&["e2e android tamil-native"])), "{}", r.stdout);
        assert_eq!(w.would_run("android"), set(&["tamil-native"]), "the failure is not cached");
        let (r, did) = w.run_lane("android", &plan, &[]);
        assert_eq!((r.exit_code, did), (0, set(&["e2e android tamil-native"])));
        let summary: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
        assert_eq!((summary["ran"].clone(), summary["cached"].as_array().unwrap().len()), (json!(["tamil-native"]), ANDROID.len() - 1), "the others are replayed with their earlier runs");
        assert_eq!(w.would_run("android"), set(&[]), "the pass is cached");
    });

    // Given run flags (an --update-goldens run), Then every test runs, cache or not
    let plan = w.e2e_plan("browser");
    let r = w.wf(&["test", "run", "--lane", "browser", "--plan", plan.to_str().unwrap(), "--sha", "seeded", "--out", w.aside.path().join("flags").to_str().unwrap(), "--", "--update-goldens"], &[]);
    let summary: Value = serde_json::from_str(r.stdout.trim().lines().last().unwrap()).unwrap();
    assert_eq!(summary["ran"].as_array().unwrap().len(), BROWSER.iter().map(|name| w.dealt_tests(name).len()).sum::<usize>(), "{}", r.stdout);
}
