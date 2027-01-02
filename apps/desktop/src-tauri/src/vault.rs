use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshSessionConfig {
    pub id: String,
    pub folder_id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String, // "password" | "key"
    pub password: Option<String>,
    pub key_id: Option<String>,
    pub sftp_auto_open: bool,
    pub terminal_theme: Option<String>,
    #[serde(default)]
    pub snippets: Option<Vec<SnippetItem>>,
    #[serde(default)]
    pub sftp_sudo: Option<bool>,
    #[serde(default)]
    pub sftp_sudo_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump_host_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployStep {
    pub id: String,
    pub label: String,
    pub command: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continue_on_error: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_sudo: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployProfile {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub preset: String,
    pub app_path: String,
    pub branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_timeout_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_flock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_check_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_check_expect_status: Option<u16>,
    #[serde(default)]
    pub steps: Vec<DeployStep>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvSnapshotItem {
    pub id: String,
    pub session_id: String,
    pub label: String,
    pub remote_path: String,
    pub environment: String,
    pub content: String,
    pub key_count: usize,
    pub sha256: String,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshKeyItem {
    pub id: String,
    pub name: String,
    pub private_key: String,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetItem {
    pub id: String,
    pub title: String,
    pub command: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbSavedQuery {
    pub id: String,
    pub title: String,
    pub query: String,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub db_connection_id: Option<String>,
    #[serde(default)]
    pub db_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, alias = "createdAt", rename = "createdAt")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    pub vault_version: i64,
    pub updated_at: String,
    pub folders: Vec<Folder>,
    pub sessions: Vec<SshSessionConfig>,
    pub keys: Vec<SshKeyItem>,
    pub snippets: Vec<SnippetItem>,
    #[serde(default)]
    pub databases: Vec<crate::dbms::DbConnectionConfig>,
    #[serde(default)]
    pub db_snippets: Vec<DbSavedQuery>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deploy_profiles: Vec<DeployProfile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env_snapshots: Vec<EnvSnapshotItem>,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            vault_version: 0,
            updated_at: Utc::now().to_rfc3339(),
            folders: vec![
                Folder {
                    id: "default-servers".into(),
                    name: "My Servers".into(),
                    parent_id: None,
                    r#type: Some("session".into()),
                }
            ],
            sessions: vec![],
            keys: vec![],
            snippets: vec![
                SnippetItem {
                    id: Uuid::new_v4().to_string(),
                    title: "System Status".into(),
                    command: "top -b -n 1 | head -n 20\n".into(),
                    description: Some("View quick CPU & RAM usage".into()),
                },
                SnippetItem {
                    id: Uuid::new_v4().to_string(),
                    title: "Disk Usage".into(),
                    command: "df -h\n".into(),
                    description: Some("Check storage disk partitions".into()),
                }
            ],
            databases: vec![],
            db_snippets: vec![
                DbSavedQuery {
                    id: Uuid::new_v4().to_string(),
                    title: "Check Table Status".into(),
                    query: "SHOW TABLE STATUS;".into(),
                    engine: Some("mysql".into()),
                    db_connection_id: None,
                    db_name: None,
                    description: Some("Show table storage, rows and data length".into()),
                    created_at: Utc::now().timestamp_millis(),
                },
                DbSavedQuery {
                    id: Uuid::new_v4().to_string(),
                    title: "Active Connections & Activity".into(),
                    query: "SELECT pid, usename, state, query FROM pg_stat_activity WHERE state != 'idle';".into(),
                    engine: Some("postgres".into()),
                    db_connection_id: None,
                    db_name: None,
                    description: Some("List non-idle PostgreSQL queries and clients".into()),
                    created_at: Utc::now().timestamp_millis(),
                }
            ],
            deploy_profiles: vec![],
            env_snapshots: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_folder_type_persistence() {
        let json = r#"{"id":"f1","name":"DB Prod","parent_id":null,"type":"db"}"#;
        let folder: Folder = serde_json::from_str(json).unwrap();
        assert_eq!(folder.r#type, Some("db".to_string()));

        let serialized = serde_json::to_string(&folder).unwrap();
        assert!(serialized.contains(r#""type":"db""#));
    }

    #[test]
    fn test_db_config_folder_and_color_persistence() {
        let json = r#"{"id":"db1","name":"Postgres","engine":"postgres","folder_id":"f1","color":"emerald"}"#;
        let db: crate::dbms::DbConnectionConfig = serde_json::from_str(json).unwrap();
        assert_eq!(db.folder_id, Some("f1".to_string()));
        assert_eq!(db.color, Some("emerald".to_string()));

        let serialized = serde_json::to_string(&db).unwrap();
        assert!(serialized.contains(r#""folder_id":"f1""#));
        assert!(serialized.contains(r#""color":"emerald""#));
    }

    #[test]
    fn test_vault_backward_compat_plans_3_6_7() {
        let legacy = r#"{
            "vault_version": 1,
            "updated_at": "2027-01-01T00:00:00Z",
            "folders": [],
            "sessions": [{
                "id": "s1",
                "folder_id": null,
                "name": "Legacy",
                "host": "10.0.0.1",
                "port": 22,
                "username": "root",
                "auth_type": "password",
                "password": "secret",
                "key_id": null,
                "sftp_auto_open": false,
                "terminal_theme": null
            }],
            "keys": [],
            "snippets": []
        }"#;
        let parsed: VaultData = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.sessions[0].jump_host_id, None);
        assert!(parsed.deploy_profiles.is_empty());
        assert!(parsed.env_snapshots.is_empty());

        let reserialized = serde_json::to_string(&parsed).unwrap();
        assert!(!reserialized.contains("jump_host_id"));
        assert!(!reserialized.contains("deploy_profiles"));
        assert!(!reserialized.contains("env_snapshots"));
    }

    #[test]
    fn test_vault_roundtrip_jump_deploy_env() {
        let mut vault = VaultData::default();
        vault.sessions.push(SshSessionConfig {
            id: "s2".into(),
            folder_id: None,
            name: "Private".into(),
            host: "10.7.0.5".into(),
            port: 22,
            username: "deploy".into(),
            auth_type: "key".into(),
            password: None,
            key_id: Some("k1".into()),
            sftp_auto_open: false,
            terminal_theme: None,
            snippets: None,
            sftp_sudo: None,
            sftp_sudo_command: None,
            jump_host_id: Some("s1".into()),
        });
        vault.deploy_profiles.push(DeployProfile {
            id: "dp1".into(),
            session_id: "s2".into(),
            name: "API".into(),
            preset: "laravel".into(),
            app_path: "/var/www/api".into(),
            branch: "main".into(),
            lock_timeout_sec: Some(900),
            use_flock: Some(true),
            health_check_url: Some("http://127.0.0.1:8000/up".into()),
            health_check_expect_status: Some(200),
            steps: vec![DeployStep {
                id: "st1".into(),
                label: "Pull".into(),
                command: "git pull".into(),
                enabled: true,
                continue_on_error: None,
                use_sudo: None,
            }],
            created_at: "2027-01-02T00:00:00Z".into(),
            updated_at: "2027-01-02T00:00:00Z".into(),
        });
        vault.env_snapshots.push(EnvSnapshotItem {
            id: "es1".into(),
            session_id: "s2".into(),
            label: "prod".into(),
            remote_path: "/var/www/api/.env".into(),
            environment: "production".into(),
            content: "APP_ENV=production".into(),
            key_count: 1,
            sha256: "abc".into(),
            created_at: "2027-01-02T00:00:00Z".into(),
            restart_hint: Some("pm2:api".into()),
        });

        let json = serde_json::to_string(&vault).unwrap();
        let back: VaultData = serde_json::from_str(&json).unwrap();
        assert_eq!(back.sessions[0].jump_host_id.as_deref(), Some("s1"));
        assert_eq!(back.deploy_profiles.len(), 1);
        assert_eq!(back.env_snapshots.len(), 1);
    }
}
