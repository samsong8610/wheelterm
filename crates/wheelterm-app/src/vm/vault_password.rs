//! Master password policy for the encrypted local vault (headless / GUI shared).

pub const MIN_VAULT_PASSWORD_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultPasswordIssue {
    Empty,
    TooShort { min: usize },
    ConfirmMismatch,
}

impl VaultPasswordIssue {
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Empty => "主密码不能为空",
            Self::TooShort { min } => {
                // Static messages for common min; fallback in validate paths uses formatted in GUI.
                if *min == MIN_VAULT_PASSWORD_LEN {
                    "主密码长度至少为 8 个字符"
                } else {
                    "主密码过短"
                }
            }
            Self::ConfirmMismatch => "两次输入的主密码不一致",
        }
    }
}

pub fn validate_new_vault_password(
    password: &str,
    confirm: &str,
) -> Result<(), VaultPasswordIssue> {
    validate_nonempty_min(password)?;
    if password != confirm {
        return Err(VaultPasswordIssue::ConfirmMismatch);
    }
    Ok(())
}

pub fn validate_unlock_password(password: &str) -> Result<(), VaultPasswordIssue> {
    validate_nonempty_min(password)
}

fn validate_nonempty_min(password: &str) -> Result<(), VaultPasswordIssue> {
    let trimmed = password.trim();
    if trimmed.is_empty() {
        return Err(VaultPasswordIssue::Empty);
    }
    if password.len() < MIN_VAULT_PASSWORD_LEN {
        return Err(VaultPasswordIssue::TooShort {
            min: MIN_VAULT_PASSWORD_LEN,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_password() {
        assert_eq!(
            validate_new_vault_password("", ""),
            Err(VaultPasswordIssue::Empty)
        );
    }

    #[test]
    fn rejects_short_password() {
        assert_eq!(
            validate_new_vault_password("short", "short"),
            Err(VaultPasswordIssue::TooShort {
                min: MIN_VAULT_PASSWORD_LEN
            })
        );
    }

    #[test]
    fn rejects_mismatch() {
        assert_eq!(
            validate_new_vault_password("long-enough", "other-one"),
            Err(VaultPasswordIssue::ConfirmMismatch)
        );
    }

    #[test]
    fn accepts_valid_pair() {
        assert!(validate_new_vault_password("long-enough", "long-enough").is_ok());
    }
}
