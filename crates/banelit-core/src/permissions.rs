/// Runtime permission model for BaneLit apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    Storage,
    Clipboard,
    Filesystem,
    Network,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Default)]
pub struct PermissionPolicy {
    pub storage: bool,
    pub clipboard: bool,
    pub filesystem: bool,
    pub network: bool,
}

impl PermissionPolicy {
    pub const fn standard_app() -> Self {
        Self {
            storage: true,
            clipboard: true,
            filesystem: false,
            network: false,
        }
    }

    pub fn check(&self, perm: Permission) -> PermissionDecision {
        let ok = match perm {
            Permission::Storage => self.storage,
            Permission::Clipboard => self.clipboard,
            Permission::Filesystem => self.filesystem,
            Permission::Network => self.network,
        };
        if ok {
            PermissionDecision::Allow
        } else {
            PermissionDecision::Deny
        }
    }
}
