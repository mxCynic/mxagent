use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Config {
    pub model: ModelConfig,
}

impl Config {
    pub fn load() -> Result<Self, ConfigError> {
        let path = std::env::var_os("MXAGENT_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("mxagent.toml"));

        if path.exists() {
            return Self::from_file(path);
        }

        Ok(Self::default())
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml(&content)
    }

    pub fn from_toml(content: &str) -> Result<Self, ConfigError> {
        toml::from_str(content).map_err(ConfigError::Parse)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model: ModelConfig::deepseek(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModelConfig {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub api_key_env: Option<String>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
}

impl ModelConfig {
    pub fn deepseek() -> Self {
        Self {
            provider: "deepseek".to_string(),
            model: "deepseek-chat".to_string(),
            base_url: Some("https://api.deepseek.com".to_string()),
            api_key: None,
            api_key_env: Some("DEEPSEEK_API_KEY".to_string()),
            temperature: None,
            max_tokens: None,
        }
    }

    pub fn resolved_api_key(&self) -> Option<String> {
        if let Some(api_key) = &self.api_key {
            return Some(api_key.clone());
        }

        self.api_key_env
            .as_deref()
            .and_then(|name| std::env::var(name).ok())
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse(toml::de::Error),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(f, "failed to read config {}: {source}", path.display())
            }
            Self::Parse(source) => write!(f, "failed to parse config: {source}"),
        }
    }
}

impl std::error::Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::{Config, ModelConfig};

    #[test]
    fn defaults_to_deepseek() {
        let config = Config::default();

        assert_eq!(config.model.provider, "deepseek");
        assert_eq!(config.model.model, "deepseek-chat");
        assert_eq!(
            config.model.base_url.as_deref(),
            Some("https://api.deepseek.com")
        );
        assert_eq!(
            config.model.api_key_env.as_deref(),
            Some("DEEPSEEK_API_KEY")
        );
    }

    #[test]
    fn parses_model_config_from_toml() {
        let config = Config::from_toml(
            r#"
            [model]
            provider = "deepseek"
            model = "deepseek-reasoner"
            base_url = "https://api.deepseek.com"
            api_key_env = "DEEPSEEK_API_KEY"
            temperature = 0.2
            max_tokens = 4096
            "#,
        )
        .unwrap();

        assert_eq!(
            config.model,
            ModelConfig {
                provider: "deepseek".to_string(),
                model: "deepseek-reasoner".to_string(),
                base_url: Some("https://api.deepseek.com".to_string()),
                api_key: None,
                api_key_env: Some("DEEPSEEK_API_KEY".to_string()),
                temperature: Some(0.2),
                max_tokens: Some(4096),
            }
        );
    }
}
