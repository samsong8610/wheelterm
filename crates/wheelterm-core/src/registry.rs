use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{CoreError, CoreResult};
use crate::profile::TransportKind;
use crate::provider::ConnectionProvider;

pub struct ProviderRegistry {
    providers: HashMap<TransportKind, Arc<dyn ConnectionProvider>>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn ConnectionProvider>) -> CoreResult<()> {
        let kind = provider.kind();
        if self.providers.contains_key(&kind) {
            return Err(CoreError::DuplicateProvider(format!("{kind:?}")));
        }
        self.providers.insert(kind, provider);
        Ok(())
    }

    pub fn get(&self, kind: TransportKind) -> CoreResult<Arc<dyn ConnectionProvider>> {
        self.providers
            .get(&kind)
            .cloned()
            .ok_or_else(|| CoreError::ProviderNotRegistered(format!("{kind:?}")))
    }

    pub fn kinds(&self) -> impl Iterator<Item = TransportKind> + '_ {
        self.providers.keys().copied()
    }
}
