//! Sandboxed Rust plugin API gated by `PermissionPolicy`.

use std::collections::BTreeMap;

use crate::permissions::{Permission, PermissionDecision, PermissionPolicy};

/// A Rust plugin whose operations are gated by `PermissionPolicy`.
pub trait BaneLitPlugin: Send + Sync {
    fn name(&self) -> &str;
    fn required_permissions(&self) -> Vec<Permission>;
    fn invoke(&mut self, op: &str, arg: &str, perms: &PermissionPolicy) -> Result<String, String>;
}

/// Registry of sandboxed plugins attached to a `ScriptState`.
#[derive(Default)]
pub struct PluginRegistry {
    plugins: BTreeMap<String, Box<dyn BaneLitPlugin>>,
}

impl PluginRegistry {
    pub fn register(&mut self, plugin: Box<dyn BaneLitPlugin>) {
        self.plugins.insert(plugin.name().to_string(), plugin);
    }

    pub fn call(
        &mut self,
        name: &str,
        op: &str,
        arg: &str,
        perms: &PermissionPolicy,
    ) -> Result<String, String> {
        let Some(plugin) = self.plugins.get_mut(name) else {
            return Err(format!("unknown plugin `{name}`"));
        };
        for req in plugin.required_permissions() {
            if perms.check(req) != PermissionDecision::Allow {
                return Err(format!("permission denied for plugin `{name}` ({req:?})"));
            }
        }
        plugin.invoke(op, arg, perms)
    }

    pub fn names(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EchoPlugin;
    impl BaneLitPlugin for EchoPlugin {
        fn name(&self) -> &str {
            "echo"
        }
        fn required_permissions(&self) -> Vec<Permission> {
            vec![Permission::Storage]
        }
        fn invoke(
            &mut self,
            op: &str,
            arg: &str,
            _perms: &PermissionPolicy,
        ) -> Result<String, String> {
            Ok(format!("{op}:{arg}"))
        }
    }

    #[test]
    fn plugin_registry_denies_without_required_permission() {
        let mut reg = PluginRegistry::default();
        reg.register(Box::new(EchoPlugin));
        let mut perms = PermissionPolicy::standard_app();
        let err = reg.call("echo", "ping", "hi", &perms).unwrap_err();
        assert!(err.contains("permission denied"));

        perms.storage = true;
        assert_eq!(reg.call("echo", "ping", "hi", &perms).unwrap(), "ping:hi");
    }
}
