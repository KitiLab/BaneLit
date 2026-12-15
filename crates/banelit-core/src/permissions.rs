/// Runtime permission model for BaneLit apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    Storage,
    Clipboard,
    Filesystem,
    Network,
    Menu,
    Tray,
    Windows,
    Notifications,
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
    pub menu: bool,
    pub tray: bool,
    pub windows: bool,
    pub notifications: bool,
    pub allowed_hosts: Vec<String>,
}

impl PermissionPolicy {
    pub const fn standard_app() -> Self {
        Self {
            storage: false,
            clipboard: false,
            filesystem: false,
            network: false,
            menu: false,
            tray: false,
            windows: false,
            notifications: false,
            allowed_hosts: Vec::new(),
        }
    }

    /// Default permissions granted to both dev (`run`, `test`, `dev`) and packaged apps.
    pub const fn packaged_app() -> Self {
        Self {
            storage: true,
            clipboard: false,
            filesystem: false,
            network: false,
            menu: false,
            tray: false,
            windows: false,
            notifications: false,
            allowed_hosts: Vec::new(),
        }
    }

    pub fn is_host_allowed(&self, url_str: &str) -> bool {
        if !self.network || self.allowed_hosts.is_empty() {
            return false;
        }
        if url_str.bytes().any(|b| b <= 0x20 || b == 0x7f) {
            return false;
        }
        let Ok(parsed) = url::Url::parse(url_str) else {
            return false;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return false;
        }
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return false;
        }
        // Reject raw '@' in authority even with empty userinfo (e.g. https://@host)
        if parsed.authority().contains('@') {
            return false;
        }
        let Some(host) = parsed.host_str() else {
            return false;
        };
        if host.is_empty() {
            return false;
        }
        self.allowed_hosts
            .iter()
            .any(|h| h.eq_ignore_ascii_case(host))
    }

    pub fn check(&self, perm: Permission) -> PermissionDecision {
        let ok = match perm {
            Permission::Storage => self.storage,
            Permission::Clipboard => self.clipboard,
            Permission::Filesystem => self.filesystem,
            Permission::Network => self.network,
            Permission::Menu => self.menu,
            Permission::Tray => self.tray,
            Permission::Windows => self.windows,
            Permission::Notifications => self.notifications,
        };
        if ok {
            PermissionDecision::Allow
        } else {
            PermissionDecision::Deny
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_app_denies_all_by_default() {
        let p = PermissionPolicy::standard_app();
        assert_eq!(p.check(Permission::Storage), PermissionDecision::Deny);
        assert_eq!(p.check(Permission::Clipboard), PermissionDecision::Deny);
        assert_eq!(p.check(Permission::Filesystem), PermissionDecision::Deny);
        assert_eq!(p.check(Permission::Network), PermissionDecision::Deny);
        assert!(!p.is_host_allowed("https://example.com/"));
    }

    #[test]
    fn is_host_allowed_denies_when_allowlist_empty() {
        let p = PermissionPolicy {
            network: true,
            allowed_hosts: Vec::new(),
            ..Default::default()
        };
        assert!(!p.is_host_allowed("https://example.com/"));
    }

    #[test]
    fn is_host_allowed_rejects_userinfo_and_port_spoof() {
        let p = PermissionPolicy {
            network: true,
            allowed_hosts: vec!["api.example.com".into()],
            ..Default::default()
        };
        assert!(!p.is_host_allowed("http://api.example.com:80@127.0.0.1:18999/secret"));
        assert!(!p.is_host_allowed("https://user@api.example.com/ok"));
        assert!(!p.is_host_allowed("https://api.example.com.evil.com/"));
        assert!(p.is_host_allowed("https://api.example.com/ok"));
        assert!(p.is_host_allowed("https://API.EXAMPLE.COM:443/ok"));
    }
}
