//! New tunnel modal draft validation (extends [`NewTunnelDraft`] with UI fields).

use wheelterm_core::CoreResult;

use super::tunnel_panel::{NewTunnelDraft, TunnelKindDraft};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TunnelFormFields {
    pub name: String,
    pub kind: TunnelKindDraft,
    pub bind_host: String,
    pub bind_port: String,
    pub target_host: String,
    pub target_port: String,
}

#[derive(Debug, Clone, Default)]
pub struct TunnelFormErrors {
    pub bind_port: Option<String>,
    pub target_host: Option<String>,
    pub target_port: Option<String>,
    pub general: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TunnelFormModal {
    pub fields: TunnelFormFields,
    pub errors: TunnelFormErrors,
    pub visible: bool,
}

impl TunnelFormModal {
    pub fn open() -> Self {
        Self {
            fields: TunnelFormFields {
                bind_host: "127.0.0.1".into(),
                ..Default::default()
            },
            errors: TunnelFormErrors::default(),
            visible: true,
        }
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.errors = TunnelFormErrors::default();
    }

    pub fn validate(&mut self) -> bool {
        self.errors = TunnelFormErrors::default();
        let bind_port = match self.fields.bind_port.trim().parse::<u16>() {
            Ok(0) => {
                self.errors.bind_port = Some("Bind port required".into());
                return false;
            }
            Err(_) => {
                self.errors.bind_port = Some("Invalid bind port".into());
                return false;
            }
            Ok(p) => p,
        };
        if self.fields.kind != TunnelKindDraft::Dynamic {
            if self.fields.target_host.trim().is_empty() {
                self.errors.target_host = Some("Target host required".into());
                return false;
            }
            if self.fields.target_port.trim().parse::<u16>().is_err() {
                self.errors.target_port = Some("Invalid target port".into());
                return false;
            }
        }
        let _ = bind_port;
        true
    }

    pub fn to_draft(&self) -> CoreResult<NewTunnelDraft> {
        let bind_port = self
            .fields
            .bind_port
            .trim()
            .parse()
            .map_err(|_| wheelterm_core::CoreError::InvalidProfile("bind port".into()))?;
        let target_port = self.fields.target_port.trim().parse().unwrap_or(0);
        let draft = NewTunnelDraft {
            kind: self.fields.kind,
            bind_port,
            target_host: self.fields.target_host.clone(),
            target_port,
        };
        draft.validate_and_build()?;
        Ok(draft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::TunnelRule;

    #[test]
    fn dynamic_skips_target() {
        let mut modal = TunnelFormModal::open();
        modal.fields.kind = TunnelKindDraft::Dynamic;
        modal.fields.bind_port = "1080".into();
        assert!(modal.validate());
        let rule = modal.to_draft().unwrap().validate_and_build().unwrap();
        assert!(matches!(rule, TunnelRule::Dynamic(_)));
    }

    #[test]
    fn local_requires_target_port() {
        let mut modal = TunnelFormModal::open();
        modal.fields.kind = TunnelKindDraft::Local;
        modal.fields.bind_port = "8080".into();
        modal.fields.target_host = "db".into();
        modal.fields.target_port = "5432".into();
        assert!(modal.validate());
    }

    #[test]
    fn zero_bind_port_rejected() {
        let mut modal = TunnelFormModal::open();
        modal.fields.bind_port = "0".into();
        assert!(!modal.validate());
    }
}
