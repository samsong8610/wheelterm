//! Modal focus priority and Esc / Enter keyboard policy (headless).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveModal {
    None,
    VaultSetup,
    LockScreen,
    ChangeVaultPassword,
    HostKey,
    PasteConfirm,
    CommandPalette,
    RuntimeHealth,
    ProfileForm,
    DeleteProfileConfirm,
    TunnelForm,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalEscapeOutcome {
    NoOp,
    Dismiss,
    /// Lock screen when vault unlock is mandatory — Esc does not dismiss.
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalEnterOutcome {
    NoOp,
    ConfirmPrimary,
}

/// Pick the topmost modal for keyboard routing (highest z-order wins).
pub fn resolve_active_modal(inputs: ModalStackInputs) -> ActiveModal {
    if inputs.vault_setup {
        return ActiveModal::VaultSetup;
    }
    if inputs.lock_screen {
        return ActiveModal::LockScreen;
    }
    if inputs.change_vault_password {
        return ActiveModal::ChangeVaultPassword;
    }
    if inputs.host_key {
        return ActiveModal::HostKey;
    }
    if inputs.paste_confirm {
        return ActiveModal::PasteConfirm;
    }
    if inputs.command_palette {
        return ActiveModal::CommandPalette;
    }
    if inputs.runtime_health {
        return ActiveModal::RuntimeHealth;
    }
    if inputs.delete_profile_confirm {
        return ActiveModal::DeleteProfileConfirm;
    }
    if inputs.profile_form {
        return ActiveModal::ProfileForm;
    }
    if inputs.tunnel_form {
        return ActiveModal::TunnelForm;
    }
    if inputs.settings {
        return ActiveModal::Settings;
    }
    ActiveModal::None
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ModalStackInputs {
    pub vault_setup: bool,
    pub lock_screen: bool,
    pub lock_screen_esc_blocked: bool,
    pub change_vault_password: bool,
    pub host_key: bool,
    pub paste_confirm: bool,
    pub command_palette: bool,
    pub runtime_health: bool,
    pub profile_form: bool,
    pub delete_profile_confirm: bool,
    pub tunnel_form: bool,
    pub settings: bool,
}

pub fn modal_blocks_global_shortcuts(active: ActiveModal) -> bool {
    !matches!(active, ActiveModal::None)
}

pub fn on_modal_escape(active: ActiveModal, lock_esc_blocked: bool) -> ModalEscapeOutcome {
    match active {
        ActiveModal::None => ModalEscapeOutcome::NoOp,
        ActiveModal::LockScreen if lock_esc_blocked => ModalEscapeOutcome::Blocked,
        ActiveModal::VaultSetup
        | ActiveModal::LockScreen
        | ActiveModal::ChangeVaultPassword
        | ActiveModal::HostKey
        | ActiveModal::PasteConfirm
        | ActiveModal::CommandPalette
        | ActiveModal::RuntimeHealth
        | ActiveModal::ProfileForm
        | ActiveModal::DeleteProfileConfirm
        | ActiveModal::TunnelForm
        | ActiveModal::Settings => ModalEscapeOutcome::Dismiss,
    }
}

pub fn on_modal_enter(active: ActiveModal) -> ModalEnterOutcome {
    match active {
        ActiveModal::HostKey
        | ActiveModal::PasteConfirm
        | ActiveModal::CommandPalette
        | ActiveModal::RuntimeHealth
        | ActiveModal::VaultSetup
        | ActiveModal::ChangeVaultPassword
        | ActiveModal::LockScreen
        | ActiveModal::ProfileForm
        | ActiveModal::DeleteProfileConfirm
        | ActiveModal::TunnelForm
        | ActiveModal::Settings => ModalEnterOutcome::ConfirmPrimary,
        ActiveModal::None => ModalEnterOutcome::NoOp,
    }
}

pub const MODAL_CARD_RADIUS_PX: f32 = 8.0;
pub const MODAL_SCRIM_OPACITY: f32 = 0.82;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_setup_wins_over_palette() {
        let m = resolve_active_modal(ModalStackInputs {
            vault_setup: true,
            command_palette: true,
            ..Default::default()
        });
        assert_eq!(m, ActiveModal::VaultSetup);
    }

    #[test]
    fn esc_dismisses_palette_and_health() {
        assert_eq!(
            on_modal_escape(ActiveModal::CommandPalette, false),
            ModalEscapeOutcome::Dismiss
        );
        assert_eq!(
            on_modal_escape(ActiveModal::RuntimeHealth, false),
            ModalEscapeOutcome::Dismiss
        );
    }

    #[test]
    fn forced_lock_blocks_escape() {
        assert_eq!(
            on_modal_escape(ActiveModal::LockScreen, true),
            ModalEscapeOutcome::Blocked
        );
        assert_eq!(
            on_modal_escape(ActiveModal::LockScreen, false),
            ModalEscapeOutcome::Dismiss
        );
    }

    #[test]
    fn enter_confirms_host_key_and_palette() {
        assert_eq!(
            on_modal_enter(ActiveModal::HostKey),
            ModalEnterOutcome::ConfirmPrimary
        );
        assert_eq!(
            on_modal_enter(ActiveModal::CommandPalette),
            ModalEnterOutcome::ConfirmPrimary
        );
    }

    #[test]
    fn profile_form_wins_over_tunnel_form() {
        let m = resolve_active_modal(ModalStackInputs {
            profile_form: true,
            tunnel_form: true,
            ..Default::default()
        });
        assert_eq!(m, ActiveModal::ProfileForm);
    }

    #[test]
    fn delete_confirm_wins_over_profile_form() {
        let m = resolve_active_modal(ModalStackInputs {
            delete_profile_confirm: true,
            profile_form: true,
            ..Default::default()
        });
        assert_eq!(m, ActiveModal::DeleteProfileConfirm);
    }
}
