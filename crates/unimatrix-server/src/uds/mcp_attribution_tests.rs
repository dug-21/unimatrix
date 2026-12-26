//! #1083: persisted audit rows carry the calling session's `clientInfo.name` on the
//! stream transports (UDS listener, stdio-shaped duplex).

use std::time::Duration;

use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, ClientCapabilities, ClientInfo, Implementation};
use rmcp::service::{RoleClient, RunningService};
use tokio::io::{AsyncRead, AsyncWrite};

use super::mcp_listener::start_mcp_uds_listener;
use crate::infra::shutdown::new_daemon_token;
use crate::mcp::client_type::tests::{assert_attributed, audit_rows};
use crate::server::UnimatrixServer;
use crate::server::tests::make_server;

type Client = RunningService<RoleClient, ClientInfo>;

async fn connect<S>(stream: S, name: &str) -> Client
where
    S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    let info = ClientInfo::new(
        ClientCapabilities::default(),
        Implementation::new(name, "0"),
    );
    rmcp::serve_client(info, stream).await.expect("handshake")
}

async fn lookup(client: &Client) {
    let args = serde_json::json!({"topic": "attribution"});
    let params = CallToolRequestParams::new("context_lookup")
        .with_arguments(args.as_object().expect("object").clone());
    client.call_tool(params).await.expect("context_lookup");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_uds_concurrent_sessions_each_attributed_to_own_client() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("mcp.sock");
    let server = make_server().await;
    let token = new_daemon_token();
    let (handle, _guard) = start_mcp_uds_listener(&path, server.clone(), token.clone())
        .await
        .expect("listener binds");

    // Both sessions are live before either makes a call.
    let stream = || tokio::net::UnixStream::connect(&path);
    let a = connect(stream().await.expect("connect a"), "uds-a").await;
    let b = connect(stream().await.expect("connect b"), "uds-b").await;
    lookup(&a).await;
    audit_rows(&server, "context_lookup", 1).await;
    lookup(&b).await;

    let rows = audit_rows(&server, "context_lookup", 2).await;
    assert_eq!(rows.len(), 2);
    assert_attributed(&rows[0], "uds-a");
    assert_attributed(&rows[1], "uds-b");

    a.cancel().await.ok();
    b.cancel().await.ok();
    token.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(5), handle).await;
}

/// One lookup over an in-memory duplex session (stdio shape: no HTTP `Parts`).
async fn lookup_over_duplex(client_name: &str) -> UnimatrixServer {
    let server = make_server().await;
    let (server_io, client_io) = tokio::io::duplex(4096);
    let serving = server.clone();
    let task = tokio::spawn(async move {
        if let Ok(running) = serving.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let client = connect(client_io, client_name).await;
    lookup(&client).await;
    audit_rows(&server, "context_lookup", 1).await;
    client.cancel().await.ok();
    task.abort();
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn test_stdio_session_attributed_to_client() {
    let server = lookup_over_duplex("codex-mcp-client").await;
    let rows = audit_rows(&server, "context_lookup", 1).await;
    assert_attributed(&rows[0], "codex-mcp-client");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_stdio_empty_client_name_leaves_attribution_blank() {
    let server = lookup_over_duplex("").await;
    let rows = audit_rows(&server, "context_lookup", 1).await;
    assert_eq!(rows[0].agent_attribution, "");
    assert_eq!(rows[0].metadata, "{}");
}
