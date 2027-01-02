/// `wf android`'s own verbs beside the command table's.
pub const ANDROID_VERBS: &[&str] = &["adb", "hierarchy", "list-devices", "stack", "start-device", "stop-device", "test"];

/// `wf browser`'s own verbs beside the command table's.
pub const BROWSER_VERBS: &[&str] = &[
    "check-taps", "debug-eval", "debug-pause", "debug-resume", "debug-step", "hierarchy", "layers", "list-devices",
    "set-breakpoint", "set-camera-input", "start", "start-device", "status", "stop", "stop-device", "tailnet-forward", "test",
    "tunnel",
];
