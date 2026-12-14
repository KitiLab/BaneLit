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
    pub allowed_hosts: Vec<String>,
}

impl PermissionPolicy {
    pub const fn standard_app() -> Self {
        Self {
            storage: true,
            clipboard: true,
            filesystem: false,
            network: false,
            allowed_hosts: Vec::new(),
        }
    }

    pub fn is_host_allowed(&self, url: &str) -> bool {
        if !self.network {
            return false;
        }
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"));
        let Some(rest) = rest else {
            return false;
        };
        let authority = rest.split('/').next().unwrap_or("");
        let host = authority.split(':').next().unwrap_or("");
        if host.is_empty() {
            return false;
        }
        self.allowed_hosts.is_empty()
            || self
                .allowed_hosts
                .iter()
                .any(|h| h.eq_ignore_ascii_case(host))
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
