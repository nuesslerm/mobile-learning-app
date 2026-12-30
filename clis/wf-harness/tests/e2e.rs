//! The e2e tests of `wf browser` and `wf bench`'s browser journey: a real Chromium, a real ffmpeg, the real Rust daemon. The flow
//! tests (`flow.rs`) double all of them.
#[allow(dead_code)]
#[path = "flow/support/mod.rs"]
mod support;

#[path = "e2e_support/browser.rs"]
mod browser_support;

#[path = "e2e_units/testing/recording_validation.rs"]
mod recording_validation;

#[path = "e2e_units/testing/browser_observation.rs"]
mod browser_observation;

#[path = "e2e_units/testing/browser_layers.rs"]
mod browser_layers;
#[path = "e2e_units/testing/figma_capture.rs"]
mod figma_capture;

#[path = "e2e_units/testing/device_viewport.rs"]
mod device_viewport;

#[path = "e2e_units/testing/selector_actions.rs"]
mod selector_actions;

#[path = "e2e_units/testing/lua_input.rs"]
mod lua_input;

#[path = "e2e_units/testing/attached_input.rs"]
mod attached_input;

#[path = "e2e_units/testing/daemon_lifecycle.rs"]
mod daemon_lifecycle;

#[path = "e2e_units/testing/profiling.rs"]
mod profiling;

#[path = "e2e_units/testing/browser_network.rs"]
mod browser_network;

#[path = "e2e_units/testing/stroke_tracing.rs"]
mod stroke_tracing;
