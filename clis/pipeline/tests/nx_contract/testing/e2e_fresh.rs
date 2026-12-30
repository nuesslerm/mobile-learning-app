use crate::nx_cache::{last_line, set, Workspace, ANDROID, BROWSER};
use serde_json::json;

#[test]
fn an_e2e_fresh_trailer_runs_the_stage_fresh() {
    let w = Workspace::copy();
    // Given a copy that is a git repository from the start (Nx honours .gitignore only inside one, so the hashes move with it)
    w.commit("The copy");
    // And every focused test passed once on each harness, so nothing would run
    for platform in ["browser", "android"] {
        let (r, _) = w.run_lane(platform, &w.e2e_plan(platform), &[]);
        assert_eq!(r.exit_code, 0, "{}\n{}", r.stdout, r.stderr);
    }
    assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])));
    // And when the browser job builds the web export into the app's dist before its tests (git ignores it), nothing would run: a
    // built export is a product of the inputs the tests are keyed on, not one of them
    w.with_edit("frontend/mla-tamagui/dist/index.html", || assert_eq!((w.would_run("browser"), w.would_run("android")), (set(&[]), set(&[])), "a built export is no input"));
    w.with_edit("frontend/mla-tamagui/dist/wf-export.json", || assert_eq!(w.would_run("browser"), set(&[]), "its stamp is no input"));

    // When the head commit carries `E2E-Fresh: android` and changes nothing
    let sha = w.commit("Measure the Android units again\n\nE2E-Fresh: android");
    // Then the Android probe names every test, and the browser stage stays replayed: the trailer names one platform
    assert_eq!((w.would_run("browser"), w.would_run_at("android", &sha)), (set(&[]), set(&ANDROID)));
    // When the Android stage runs at that commit, Then every test ran though its inputs are unchanged, and the summary says why
    let (r, did) = w.run_lane_at("android", &w.e2e_plan("android"), &sha, &[]);
    assert_eq!((r.exit_code, did), (0, ANDROID.iter().map(|t| format!("e2e android {t}")).collect()), "{}", r.stdout);
    assert_eq!(last_line(&r)["fresh"], json!(true), "{}", r.stdout);

    // When the trailer says `all`, Then both stages run fresh
    let all = w.commit("Measure everything\n\nE2E-Fresh: all");
    assert_eq!((w.would_run_at("browser", &all), w.would_run_at("android", &all)), (set(&BROWSER), set(&ANDROID)));
    // And at a later commit without it the browser tests are replayed again, and the Android ones run: each loads the update of its own commit
    let later = w.commit("An ordinary commit");
    assert_eq!((w.would_run_at("browser", &later), w.would_run_at("android", &later)), (set(&[]), set(&ANDROID)));
    // When the stage gets run flags of its own, Then every test runs though its result is saved
    let plan = w.e2e_plan("browser");
    let r = w.wf(&["test", "run", "--lane", "browser", "--plan", plan.to_str().unwrap(), "--sha", &later, "--out", w.aside.path().join("flags").to_str().unwrap(), "--", "--update-goldens"], &[]);
    assert_eq!(last_line(&r)["ran"].as_array().unwrap().len(), BROWSER.iter().map(|name| w.dealt_tests(name).len()).sum::<usize>(), "{}", r.stdout);
}
