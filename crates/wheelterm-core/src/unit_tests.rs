#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use crate::{
        DynamicTunnel, LocalTunnel, Profile, ProfileGroup, ProviderRegistry, SerialTransportConfig,
        SshTransportConfig, TransportConfig, TransportKind, TunnelRule,
    };

    struct StubProvider {
        kind: TransportKind,
    }

    #[async_trait::async_trait]
    impl crate::ConnectionProvider for StubProvider {
        fn kind(&self) -> TransportKind {
            self.kind
        }

        fn display_name(&self) -> &'static str {
            "stub"
        }

        async fn connect(&self, profile: &Profile) -> crate::CoreResult<crate::SessionHandle> {
            Ok(crate::SessionHandle {
                id: Uuid::new_v4(),
                profile_id: profile.id,
            })
        }

        async fn open_terminal(
            &self,
            _session: &crate::SessionHandle,
        ) -> crate::CoreResult<Box<dyn crate::TerminalSession>> {
            Err(crate::CoreError::NotSupported(
                "stub has no terminal".into(),
            ))
        }
    }

    #[test]
    fn profile_serde_roundtrip() {
        let profile = Profile::new(
            "dev",
            TransportConfig::Ssh(SshTransportConfig {
                host: "example.com".into(),
                port: 22,
                username: "alice".into(),
                tunnels: vec![TunnelRule::Local(LocalTunnel {
                    bind_host: "127.0.0.1".into(),
                    bind_port: 8080,
                    target_host: "localhost".into(),
                    target_port: 80,
                })],
                ..Default::default()
            }),
        );
        let json = serde_json::to_string(&profile).expect("serialize");
        let back: Profile = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(profile, back);
    }

    #[test]
    fn local_shell_transport_serde_roundtrip() {
        use crate::LocalShellTransportConfig;
        let cfg = TransportConfig::LocalShell(LocalShellTransportConfig {
            shell: Some("/bin/bash".into()),
            args: vec!["-l".into()],
            ..Default::default()
        });
        let json = serde_json::to_string(&cfg).expect("serialize");
        let back: TransportConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(cfg, back);
    }

    #[test]
    fn serial_transport_serde_roundtrip() {
        let cfg = TransportConfig::Serial(SerialTransportConfig {
            port_name: "COM3".into(),
            baud_rate: 9600,
            ..SerialTransportConfig::default()
        });
        let json = serde_json::to_string(&cfg).expect("serialize");
        let back: TransportConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(cfg, back);
    }

    #[test]
    fn tunnel_dynamic_roundtrip() {
        let rule = TunnelRule::Dynamic(DynamicTunnel {
            bind_host: "127.0.0.1".into(),
            bind_port: 1080,
        });
        let json = serde_json::to_string(&rule).expect("serialize");
        let back: TunnelRule = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(rule, back);
    }

    #[test]
    fn profile_group_roundtrip() {
        let group = ProfileGroup {
            id: Uuid::new_v4(),
            name: "Production".into(),
            parent_id: None,
            default_profile_id: None,
        };
        let json = serde_json::to_string(&group).expect("serialize");
        let back: ProfileGroup = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(group, back);
    }

    #[test]
    fn provider_registration() {
        let mut registry = ProviderRegistry::new();
        registry
            .register(Arc::new(StubProvider {
                kind: TransportKind::Ssh,
            }))
            .expect("register ssh");
        assert!(registry.get(TransportKind::Ssh).is_ok());
        let err = registry.register(Arc::new(StubProvider {
            kind: TransportKind::Ssh,
        }));
        assert!(err.is_err());
        assert!(registry.get(TransportKind::Serial).is_err());
    }
}
