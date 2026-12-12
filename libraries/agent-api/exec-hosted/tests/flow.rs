//! The cassettes of this crate played through the test kit's replay double of `gh` and `glab`, the way the executor's flow tests play them.
use exec_testkit::{Cassette, HostedClis};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

exec_testkit::fake_entry!();

fn run(clis: &HostedClis, program: &str, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut child = Command::new(clis.dir().join(program)).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).env("GH_TOKEN", "t").spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn given_every_interaction_of_the_hosted_cassettes_when_played_then_each_call_prints_what_its_steps_hold_and_exits_with_its_code() {
    // Given the interactions of the exec-hosted cassette sets (authored, and the recorded project actions), each with the calls of one executor request
    for (name, kind) in [("exec-hosted", "imported"), ("exec-hosted-projects", "recorded")] {
        let set = Cassette::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cassettes").join(name));
        assert!(!set.interactions.is_empty() && set.provenance.kind == kind, "{name}: {}", set.provenance.kind);
        for interaction in &set.interactions {
            let clis = HostedClis::install();
            // When the double plays it and each call is started with the argv and stdin its steps hold
            clis.play(interaction, &[]);
            for rule in interaction.rules() {
                let args: Vec<&str> = rule.args.iter().map(String::as_str).collect();
                let (code, stdout, stderr) = run(&clis, &rule.program, &args, rule.stdin.as_deref().unwrap_or(""));
                // Then it prints the recorded stdout and stderr and exits with the recorded code
                assert_eq!((code, stdout, stderr), (rule.exit_code, rule.stdout.clone(), rule.stderr.clone()), "{}: {} {:?}", interaction.id, rule.program, rule.args);
            }
        }
    }
}
