//! Local shell PTY smoke (runs on Linux and Windows CI).

use wheelterm_core::{LocalShellTransportConfig, Profile, TransportConfig};

use crate::LocalShellProvider;
use wheelterm_core::{ConnectionProvider, TerminalSession};

#[tokio::test]
async fn local_shell_echo_and_resize() {
    let provider = LocalShellProvider::new();
    let mut config = LocalShellTransportConfig::default();
    #[cfg(not(windows))]
    {
        config.shell = Some("/bin/sh".into());
    }
    let profile = Profile::new("local-sh", TransportConfig::LocalShell(config));
    let handle = provider.connect(&profile).await.expect("connect");
    let session = provider
        .open_terminal(&handle)
        .await
        .expect("open terminal");

    TerminalSession::write(session.as_ref(), b"echo wheelterm-local-ok\n")
        .await
        .expect("write");
    TerminalSession::resize(session.as_ref(), 100, 30)
        .await
        .expect("resize");

    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    TerminalSession::kill(session.as_ref()).await.expect("kill");
}
