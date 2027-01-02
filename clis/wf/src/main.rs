mod infrastructure;

use infrastructure::help_table;
use infrastructure::routes;
use infrastructure::usage_row;
pub(crate) use cli_http as http;

use wf_kit::cli::{self, Recorder, Surface};

fn main() {
    pipeline::dead_refs::set_commands(routes::is_command);
    wf_harness::run::set_publisher(|dir, ran_on, record| pipeline::test_publish::publish(dir, ran_on, record, None).map(|bundle| bundle.folder));
    cli::run(&Surface {
        version: env!("CARGO_PKG_VERSION"),
        commands: routes::COMMANDS,
        // build_cache::HELP carries the `wf cache` table (compiler, status, gc, purge, event); clis/wf/tests/flow/surface.rs fails when a verb has no row in this table
        help: &[help_table::HELP, wf_fixtures::HELP, wf_design::HELP, rca::HELP, wf_bench::HELP, agent_config_sync::HELP, build_cache::HELP, ci_database::HELP, wf_lib::HELP, pipeline::HELP, wf_harness::HELP[0], wf_harness::HELP[1], wf_harness::HELP[2], harness_flow::HELP, wf_login::HELP, wf_run::HELP, pipeline::HELP, secrets::HELP, deploy::HELP, wf_tailnet::HELP],
        hooks: wf_harness::device::cli::help_hooks(),
        recorder: Some(Recorder { send_if_asked: usage_row::send_if_asked, record: usage_row::record }),
    })
}
