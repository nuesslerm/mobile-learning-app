use cli_http::Via;

const DEFAULT_SOCKS: &str = "localhost:1055";

/// How a request reaches the tailnet: through the userspace SOCKS5 listener (`WF_TAILNET_SOCKS`, default `localhost:1055`), or by the
/// environment's own routing when that is set empty.
pub fn via() -> Via {
    let address = std::env::var("WF_TAILNET_SOCKS").unwrap_or_else(|_| DEFAULT_SOCKS.into());
    if address.is_empty() {
        Via::Environment
    } else {
        Via::Socks5(address)
    }
}
