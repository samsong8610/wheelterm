//! Session sidebar tree built from [`ProfileGroup`] and [`Profile`] lists.

use std::collections::HashMap;

use uuid::Uuid;
use wheelterm_core::{Profile, ProfileGroup, ProfileId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionTreeNode {
    Group {
        id: Uuid,
        name: String,
        children: Vec<SessionTreeNode>,
    },
    Profile {
        id: ProfileId,
        name: String,
        host_label: String,
    },
}

#[derive(Debug, Default, Clone)]
pub struct SessionTreeModel {
    pub roots: Vec<SessionTreeNode>,
}

impl SessionTreeModel {
    pub fn rebuild(groups: &[ProfileGroup], profiles: &[Profile]) -> Self {
        let mut by_parent: HashMap<Option<Uuid>, Vec<&ProfileGroup>> = HashMap::new();
        for group in groups {
            by_parent.entry(group.parent_id).or_default().push(group);
        }
        for list in by_parent.values_mut() {
            list.sort_by(|a, b| a.name.cmp(&b.name));
        }

        let mut profiles_by_group: HashMap<Option<Uuid>, Vec<&Profile>> = HashMap::new();
        let mut ungrouped = Vec::new();
        for profile in profiles {
            if let Some(gid) = profile.group_id {
                profiles_by_group
                    .entry(Some(gid))
                    .or_default()
                    .push(profile);
            } else {
                ungrouped.push(profile);
            }
        }
        for list in profiles_by_group.values_mut() {
            list.sort_by(|a, b| a.name.cmp(&b.name));
        }
        ungrouped.sort_by(|a, b| a.name.cmp(&b.name));

        fn build_group(
            group: &ProfileGroup,
            by_parent: &HashMap<Option<Uuid>, Vec<&ProfileGroup>>,
            profiles_by_group: &HashMap<Option<Uuid>, Vec<&Profile>>,
        ) -> SessionTreeNode {
            let mut children = Vec::new();
            if let Some(child_groups) = by_parent.get(&Some(group.id)) {
                for child in child_groups {
                    children.push(build_group(child, by_parent, profiles_by_group));
                }
            }
            if let Some(profs) = profiles_by_group.get(&Some(group.id)) {
                for profile in profs {
                    children.push(profile_node(profile));
                }
            }
            SessionTreeNode::Group {
                id: group.id,
                name: group.name.clone(),
                children,
            }
        }

        fn profile_node(profile: &Profile) -> SessionTreeNode {
            let host_label = match &profile.transport {
                wheelterm_core::TransportConfig::Ssh(ssh) => {
                    format!("{}@{}:{}", ssh.username, ssh.host, ssh.port)
                }
                wheelterm_core::TransportConfig::Serial(s) => {
                    format!("{} @ {} baud", s.port_name, s.baud_rate)
                }
                wheelterm_core::TransportConfig::LocalShell(l) => {
                    l.shell.clone().unwrap_or_else(|| "default shell".into())
                }
            };
            SessionTreeNode::Profile {
                id: profile.id,
                name: profile.name.clone(),
                host_label,
            }
        }

        let mut roots = Vec::new();
        if let Some(top_groups) = by_parent.get(&None) {
            for group in top_groups {
                roots.push(build_group(group, &by_parent, &profiles_by_group));
            }
        }
        for profile in ungrouped {
            roots.push(profile_node(profile));
        }
        Self { roots }
    }

    pub fn profile_ids(&self) -> Vec<ProfileId> {
        let mut out = Vec::new();
        fn walk(nodes: &[SessionTreeNode], out: &mut Vec<ProfileId>) {
            for node in nodes {
                match node {
                    SessionTreeNode::Group { children, .. } => walk(children, out),
                    SessionTreeNode::Profile { id, .. } => out.push(*id),
                }
            }
        }
        walk(&self.roots, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::{SshTransportConfig, TransportConfig};

    #[test]
    fn tree_groups_and_profiles() {
        let gid = Uuid::new_v4();
        let groups = vec![ProfileGroup {
            id: gid,
            name: "Servers".into(),
            parent_id: None,
            default_profile_id: None,
        }];
        let profiles = vec![Profile {
            schema_version: 1,
            id: Uuid::new_v4(),
            name: "prod".into(),
            group_id: Some(gid),
            transport: TransportConfig::Ssh(SshTransportConfig {
                host: "example.com".into(),
                port: 22,
                username: "root".into(),
                ..Default::default()
            }),
            behavior_on_session_end: Default::default(),
        }];
        let tree = SessionTreeModel::rebuild(&groups, &profiles);
        assert_eq!(tree.roots.len(), 1);
        match &tree.roots[0] {
            SessionTreeNode::Group { children, .. } => assert_eq!(children.len(), 1),
            _ => panic!("expected group"),
        }
    }
}
