use std::{collections::BTreeMap, env, fs, io, path::Path, sync::Arc};

use jaq_core::{
    Compiler, Filter,
    data::JustLut,
    load::{Arena, File, Loader, import},
};
use jaq_json::Val;
use serde::{Deserialize, Deserializer, de};
use tracing_subscriber::EnvFilter;

pub type CompiledFilter = Filter<JustLut<Val>>;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub endpoints: BTreeMap<String, EndpointConfig>,
}

#[derive(Deserialize)]
#[serde(try_from = "EndpointDefinition")]
pub struct EndpointConfig {
    pub signing_key: Option<String>,
    pub action: Arc<ActionConfig>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct EndpointDefinition {
    signing_key: Option<String>,
    signing_key_env: Option<String>,
    #[serde(flatten)]
    action: ActionConfig,
}

impl TryFrom<EndpointDefinition> for EndpointConfig {
    type Error = String;

    fn try_from(definition: EndpointDefinition) -> Result<Self, Self::Error> {
        let signing_key = match (definition.signing_key, definition.signing_key_env) {
            (Some(_), Some(_)) => {
                return Err("set either signing-key or signing-key-env".into());
            }
            (Some(key), None) => Some(key),
            (None, Some(name)) => Some(env::var(&name).map_err(|err| match err {
                env::VarError::NotPresent => {
                    format!("ZITADEL signing key environment variable {name:?} is not set")
                }
                env::VarError::NotUnicode(_) => {
                    format!("ZITADEL signing key environment variable {name:?} must be valid UTF-8")
                }
            })?),
            (None, None) => None,
        };

        if let Some(key) = &signing_key
            && key.trim().is_empty()
        {
            return Err("ZITADEL signing key must not be blank".into());
        }

        Ok(Self {
            signing_key,
            action: Arc::new(definition.action),
        })
    }
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    content = "config",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ActionConfig {
    Transform {
        #[serde(deserialize_with = "deserialize_jq")]
        jq: CompiledFilter,
    },
}

fn deserialize_jq<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CompiledFilter, D::Error> {
    let source = String::deserialize(deserializer)?;
    let definitions = jaq_core::defs()
        .chain(jaq_std::defs())
        .chain(jaq_json::defs());
    let functions = jaq_core::funs()
        .chain(jaq_std::funs())
        .chain(jaq_json::funs());

    let arena = Arena::default();
    let source = File {
        path: (),
        code: source.as_str(),
    };
    let modules = Loader::new(definitions)
        .load(&arena, source)
        .map_err(|errors| {
            de::Error::custom(format_args!("could not parse jq filter: {errors:?}"))
        })?;

    import(&modules, |_| Err("data imports are unsupported".into()))
        .map_err(|_| de::Error::custom("jq filters cannot import data files"))?;

    Compiler::default()
        .with_funs(functions)
        .compile(modules)
        .map_err(|errors| {
            de::Error::custom(format_args!("could not compile jq filter: {errors:?}"))
        })
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let yaml = fs::read_to_string(path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("failed to read {}: {err}", path.display()),
            )
        })?;

        let config: Option<Self> = serde_saphyr::from_str(&yaml).map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid configuration in {}: {err}", path.display()),
            )
        })?;

        Ok(config.unwrap_or_default())
    }
}

pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub log_filter: EnvFilter,
}

impl AppConfig {
    pub fn from_env() -> io::Result<Self> {
        let host: String = env_or_default("HOST", "0.0.0.0")?;
        let port: u16 = env_or_default("PORT", "8080")?.parse().map_err(|err| {
            io::Error::new(io::ErrorKind::InvalidInput, format!("invalid PORT: {err}"))
        })?;
        let log_filter: EnvFilter =
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

        Ok(Self {
            host,
            port,
            log_filter,
        })
    }
}

fn env_or_default(name: &str, default: &str) -> io::Result<String> {
    match env::var(name) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(default.to_owned()),
        Err(err) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid {name}: {err}"),
        )),
    }
}
