//! What `wf design` leaves in the trace. A binary of its own, as `use_case::testing` asks.
use use_case::testing::Traced;

#[test]
fn given_a_traced_command_when_every_verb_is_run_then_each_use_case_is_a_span_with_its_outcome() {
    // Given the verbs over a showcase of one card and a canvas in memory
    let traced = Traced::default();
    let _watching = traced.watch();

    // When each is run, three of them on files the canvas does not have
    let verbs = [
        "capture --export dist --skin orca --out captures",
        "coverage",
        "undeclared --export dist --skin orca",
        "script --layers captures --skin orca --out scripts",
        "structure --layers captures --out structure.js",
        "sheet --layers captures --skin orca --out sheet.js",
        "stale --export dist",
        "screen --name Home --out screen.js",
        "tokens --out tokens.js",
        "refresh --out refresh.js",
        "unpublished",
        "publish",
        "publish --sign-in",
        "fidelity --layers captures --sheet sheet.png --boxes boxes.json",
        "layout --screens screens.json --skin orca --layers captures --real real.json",
        "pack script.js --out upload",
    ];
    let codes = verbs.map(|verb| wf_design::testing::run(&verb.split(' ').map(str::to_string).collect::<Vec<_>>()));

    // Then each use case is in the trace under its own name, and only those three are errors
    let answered = traced.answered();
    let names: Vec<_> = answered.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "ArrangePages",
            "CaptureStates",
            "CheckScreen",
            "DrawLibrary",
            "DrawSheet",
            "DrawTokens",
            "FindStale",
            "FindUndeclared",
            "ListUnpublished",
            "MeasureCoverage",
            "MeasureFidelity",
            "PackPrograms",
            "PublishLibrary",
            "RefreshInstances",
            "SignIn",
            "WriteScreenReader"
        ]
    );
    let refused: Vec<_> = answered.iter().filter(|(_, outcomes)| **outcomes == ["error"]).map(|(name, _)| name.as_str()).collect();
    assert_eq!(refused, ["CheckScreen", "MeasureFidelity", "PackPrograms"], "{answered:?}");
    assert_eq!(codes.iter().filter(|code| **code == Some(1)).count(), 3, "{codes:?}");
}
