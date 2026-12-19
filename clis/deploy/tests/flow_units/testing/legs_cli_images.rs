use crate::support::deploy_legs::check_pushes;

#[test]
fn cli_edits_select_only_the_images_that_build_from_them() {
    check_pushes(&[
        ("the T3 server's code, which builds from the clis workspace", "clis/t3-serve/core/src/application/usecases/peers.rs", &["t3-serve", "mla-map"], false),
        ("the T3 server's compose project, beside its Dockerfile", "clis/t3-serve/docker-compose.prod.yml", &["t3-serve", "mla-map"], false),
        ("the Orca server's code, which builds from the clis workspace", "clis/orca-serve/map-mobile/src/lib.rs", &["orca-serve", "mla-map"], false),
        ("the Orca agent-session mapper, which the Orca image builds from the clis workspace", "clis/orca-serve/map-agent/src/infrastructure/fold.rs", &["orca-serve", "mla-map"], false),
        ("the Orca server's compose project, beside its Dockerfile", "clis/orca-serve/docker-compose.prod.yml", &["orca-serve", "mla-map"], false),
        ("the browser driver the desktop's listener compiles", "clis/cdp/src/lib.rs", &["rca-exec", "vnc-auth-session"], false),
        ("the kit the desktop's listener builds on", "clis/wf-kit/src/infrastructure/time.rs", &["t3-serve", "orca-serve", "mla-map", "rca-exec", "vnc-auth-session"], false),
        ("the secrets crate the desktop's listener builds on", "clis/secrets/src/infrastructure/secrets/mod.rs", &["vnc-auth-session"], false),
        ("the VM crate the desktop's listener reaches the tailnet through", "clis/wf-tailnet/src/vmops.rs", &["vnc-auth-session"], false),
        ("the login crate the desktop's listener is", "clis/wf-login/src/infrastructure/vnc/engine.rs", &["vnc-auth-session"], false),
        ("wf outside the listener, which no image holds", "clis/wf/src/main.rs", &[], false),
        ("the mimic core's code, of which the Orca and T3 images copy only the manifest and stub the library, so no image rebuilds", "clis/mimic/core/src/domain/differ.rs", &[], false),
        ("the mimic CLI's adapters, which no image holds", "clis/mimic/cli/src/adapters/stdio.rs", &[], false),
        ("the mimic core's manifest, a library the Orca and T3 images take from the registry, so no image rebuilds", "clis/mimic/core/Cargo.toml", &[], false),
        ("the CLIs' lockfile", "clis/Cargo.lock", &[], false),
    ]);
}
