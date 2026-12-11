//! Declarative usage source manifests and response-header extraction.
//!
//! A source maps a small, fixed set of numeric response headers into one
//! display-only allowance reading. It performs no network I/O and executes no
//! code. See `specs/usage-analytics/sources/spec.md`.
use crate::{Error, Result, config::Config, storage::Store, usage::ReadingRow};
use axum::http::{HeaderMap, HeaderName};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) const DIRECTORY: &str = "usage-sources";
pub(crate) const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
pub(crate) const MAX_SELECTORS: usize = 16;
pub(crate) const MAX_HEADERS: usize = 8;
pub(crate) const MAX_HEADER_VALUE_BYTES: usize = 1024;
pub(crate) const MAX_HEADER_BYTES: usize = 8192;

const DENIED_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "www-authenticate",
    "proxy-authenticate",
    "x-api-key",
    "api-key",
    "x-auth-token",
    "x-session-id",
    "x-request-id",
    "request-id",
    "x-correlation-id",
    "traceparent",
    "tracestate",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Basis {
    Credit,
    RemainingPercent,
    ConsumedPercent,
}

impl Basis {
    fn from_manifest(value: &str) -> Option<Self> {
        match value {
            "credit" => Some(Self::Credit),
            "remaining_percent" => Some(Self::RemainingPercent),
            "consumed_percent" => Some(Self::ConsumedPercent),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Credit => "credit",
            Self::RemainingPercent => "remaining_percent",
            Self::ConsumedPercent => "consumed_percent",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Status {
    Success,
    Any,
}

impl Status {
    fn matches(self, status: u16) -> bool {
        match self {
            Self::Success => (200..300).contains(&status),
            Self::Any => true,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Any => "any",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) reference: Option<String>,
    pub(crate) window: String,
    pub(crate) basis: Basis,
    pub(crate) unit: Option<String>,
    pub(crate) status: Status,
    /// Field name (`remaining`, `used`, `total`, or `percent`) to header name.
    selectors: BTreeMap<String, String>,
}

impl Source {
    pub(crate) fn identity(&self) -> String {
        format!("plugin:{}@{}", self.id, self.version)
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "version": self.version,
            "title": self.title,
            "description": self.description,
            "reference": self.reference,
            "window": self.window,
            "basis": self.basis.as_str(),
            "unit": self.unit,
            "status": self.status.as_str(),
        })
    }

    /// Installed manifest path after verifying the tmax-owned directory is a
    /// real directory, not a symlink.
    pub(crate) fn checked_path(store: &Store, id: &str) -> Result<PathBuf> {
        Ok(source_directory(store)?.join(format!("{id}.toml")))
    }

    pub(crate) fn from_path(path: &Path) -> Result<Self> {
        load_manifest(path).map(|(source, _)| source)
    }
    pub(crate) fn from_text(text: &str) -> Result<Self> {
        let raw: RawManifest = serde_path_to_error::deserialize(toml::Deserializer::new(text))
            .map_err(|error| {
                Error::new(
                    "invalid_usage_source",
                    "The usage source manifest has an unknown or invalid field",
                )
                .field(error.path().to_string())
            })?;
        raw.validate()
    }

    /// Extract one reading from an already received response.
    ///
    /// `None` means the manifest's status filter excludes this response.
    /// `Some(Missing)` means the response was eligible but a declared header
    /// was absent, malformed, or outside its bounded range.
    pub(crate) fn extract(
        &self,
        provider: &str,
        provider_identity: &str,
        authorization_generation: &str,
        status: u16,
        headers: &HeaderMap,
        observed_at: DateTime<Utc>,
    ) -> Option<Extraction> {
        if !self.status.matches(status) {
            return None;
        }
        let mut values = BTreeMap::new();
        let mut bytes = 0usize;
        for (field, name) in &self.selectors {
            let Some(value) = headers.get(name).and_then(|value| value.to_str().ok()) else {
                return Some(Extraction::Missing);
            };
            if value.len() > MAX_HEADER_VALUE_BYTES {
                return Some(Extraction::Missing);
            }
            bytes = bytes.saturating_add(value.len());
            if bytes > MAX_HEADER_BYTES {
                return Some(Extraction::Missing);
            }
            let Some(normalized) = normalize_decimal(value) else {
                return Some(Extraction::Missing);
            };
            values.insert(field.as_str(), normalized);
        }
        if !self.values_valid(&values) {
            return Some(Extraction::Missing);
        }
        let basis = self.basis.as_str();
        let (percent, counters) = match self.basis {
            Basis::Credit => {
                let mut counters = Map::new();
                for field in ["remaining", "used", "total"] {
                    if let Some(value) = values.get(field) {
                        counters.insert((*field).to_owned(), Value::String(value.clone()));
                    }
                }
                (None, Some(Value::Object(counters).to_string()))
            }
            Basis::RemainingPercent | Basis::ConsumedPercent => {
                (values.get("percent").cloned(), None)
            }
        };
        let observed_at_ms = observed_at.timestamp_millis();
        Some(Extraction::Reading(Box::new(ReadingRow {
            observed_at_ms,
            received_at_ms: Utc::now().timestamp_millis(),
            provider: provider.to_owned(),
            binding: crate::usage::readings::binding_handle(
                provider_identity,
                authorization_generation,
            ),
            window: self.window.clone(),
            basis: basis.to_owned(),
            percent,
            counters,
            unit: self.unit.clone(),
            source: self.identity(),
            access_state: Some("unknown".into()),
            reset: json!({"kind": "none"}),
            freshness: Some(
                json!({
                    "state": "unqualified",
                    "reason_code": "source_validity_unavailable"
                })
                .to_string(),
            ),
        })))
    }

    fn values_valid(&self, values: &BTreeMap<&str, String>) -> bool {
        match self.basis {
            Basis::Credit => {
                if values.get("percent").is_some() {
                    return false;
                }
                if let Some(total) = values.get("total") {
                    if decimal_is_zero(total) {
                        return false;
                    }
                    for field in ["remaining", "used"] {
                        if values
                            .get(field)
                            .is_some_and(|value| decimal_cmp(value, total) == Ordering::Greater)
                        {
                            return false;
                        }
                    }
                }
                values.contains_key("remaining") || values.contains_key("used")
            }
            Basis::RemainingPercent | Basis::ConsumedPercent => values
                .get("percent")
                .is_some_and(|value| decimal_cmp(value, "100") != Ordering::Greater),
        }
    }
}

pub(crate) enum Extraction {
    Reading(Box<ReadingRow>),
    Missing,
}

fn source_directory(store: &Store) -> Result<PathBuf> {
    let directory = store.root.join(DIRECTORY);
    match std::fs::symlink_metadata(&directory) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => Err(Error::new(
            "invalid_usage_source",
            "The usage source directory is not a regular directory",
        )
        .field("path")),
        Ok(_) => Ok(directory),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(directory),
        Err(_) => Err(Error::new(
            "usage_source_unavailable",
            "The usage source directory cannot be read",
        )
        .field("path")),
    }
}

fn load_manifest(path: &Path) -> Result<(Source, Vec<u8>)> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    #[cfg(not(unix))]
    if std::fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_symlink())
        .unwrap_or(true)
    {
        return Err(Error::new(
            "invalid_usage_source",
            "A usage source manifest must be a regular file, not a symlink",
        )
        .field("path"));
    }
    let mut file = options.open(path).map_err(|_| {
        Error::new(
            "usage_source_unavailable",
            "The usage source manifest cannot be read",
        )
        .field("path")
    })?;
    let metadata = file.metadata().map_err(|_| {
        Error::new(
            "usage_source_unavailable",
            "The usage source manifest cannot be read",
        )
        .field("path")
    })?;
    if !metadata.is_file() || metadata.len() > MAX_MANIFEST_BYTES {
        return Err(Error::new(
            "invalid_usage_source",
            "A usage source manifest must be a regular file within the size bound",
        )
        .field("path"));
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| {
            Error::new(
                "usage_source_unavailable",
                "The usage source manifest cannot be read",
            )
            .field("path")
        })?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(Error::new(
            "invalid_usage_source",
            "The usage source manifest is oversized",
        )
        .field("path"));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        Error::new(
            "invalid_usage_source",
            "The usage source manifest must be UTF-8",
        )
        .field("path")
    })?;
    let source = Source::from_text(text)?;
    Ok((source, bytes))
}

pub(crate) fn validate_declaration(
    store: &Store,
    declaration: &crate::config::UsageSourceDeclaration,
) -> Result<Source> {
    let path = Source::checked_path(store, &declaration.plugin).map_err(|error| {
        Error::new("invalid_configuration", &error.message).field("usage_source")
    })?;
    let source = Source::from_path(&path).map_err(|error| {
        Error::new("invalid_configuration", &error.message).field("usage_source")
    })?;
    if source.id != declaration.plugin || source.version != declaration.version {
        return Err(Error::new(
            "invalid_configuration",
            "The installed usage source does not match the declared plugin and version",
        )
        .field("usage_source"));
    }
    Ok(source)
}

/// The enabled sources of one loaded configuration, keyed by provider ID.
#[derive(Clone, Default)]
pub(crate) struct UsageSources {
    by_provider: BTreeMap<String, Arc<Source>>,
}

impl UsageSources {
    pub(crate) fn load(store: &Store, config: &Config) -> Self {
        let mut sources = Self::default();
        for (provider, declaration) in config.providers.iter().filter_map(|(provider, value)| {
            value
                .usage_source
                .as_ref()
                .map(|declaration| (provider, declaration))
        }) {
            let Ok(path) = Source::checked_path(store, &declaration.plugin) else {
                continue;
            };
            let Ok(source) = Source::from_path(&path) else {
                continue;
            };
            if source.id != declaration.plugin || source.version != declaration.version {
                continue;
            }
            sources
                .by_provider
                .insert(provider.clone(), Arc::new(source));
        }
        sources
    }

    pub(crate) fn get(&self, provider: &str) -> Option<&Source> {
        self.by_provider.get(provider).map(Arc::as_ref)
    }
}

/// Handle the `usage source` command family. These commands read or mutate the
/// local manifest directory only; they never contact a provider.
pub(crate) fn handle(store: &Store, request: &crate::Request) -> Result<Value> {
    match request.command.join(" ").as_str() {
        "usage source list" => list(store),
        "usage source inspect" => inspect(store, crate::operations::operand(request, 0)?),
        "usage source validate" => validate(crate::operations::operand(request, 0)?),
        "usage source add" => add(store, request),
        "usage source remove" => remove(store, request),
        _ => Err(Error::new(
            "unsupported_operation",
            "Unknown usage source operation",
        )),
    }
}

fn list(store: &Store) -> Result<Value> {
    let (references, references_error) = references_or_error(store);
    let directory = source_directory(store)?;
    let mut entries = Vec::new();
    if let Ok(read) = std::fs::read_dir(&directory) {
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("toml") {
                continue;
            }
            let file_id = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_owned();
            let (id, version, valid, error) = match Source::from_path(&path) {
                Ok(source) if source.id == file_id => (
                    source.id.clone(),
                    Some(source.version.clone()),
                    true,
                    Value::Null,
                ),
                Ok(source) => (
                    file_id,
                    Some(source.version.clone()),
                    false,
                    json!({"code":"invalid_usage_source","message":"The installed manifest ID does not match its installed file name","field":"id"}),
                ),
                Err(failure) => (
                    file_id,
                    None,
                    false,
                    json!({"code":failure.code,"message":failure.message,"field":failure.field}),
                ),
            };
            entries.push(json!({
                "id": id,
                "version": version,
                "valid": valid,
                "error": error,
                "providers": references.get(&id).cloned().unwrap_or_default(),
            }));
        }
    }
    entries.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    let omitted = entries.len().saturating_sub(64);
    entries.truncate(64);
    Ok(
        json!({"sources": entries, "omitted_sources": omitted, "references_error": references_error}),
    )
}

fn inspect(store: &Store, id: &str) -> Result<Value> {
    if !valid_id(id) {
        return Err(Error::new("invalid_arguments", "Invalid usage source plugin ID").field("id"));
    }
    let path = Source::checked_path(store, id)?;
    if !path.exists() {
        return Err(Error::new(
            "unknown_resource",
            "The usage source plugin is not installed",
        )
        .field("id"));
    }
    let source = Source::from_path(&path)?;
    if source.id != id {
        return Err(Error::new(
            "invalid_usage_source",
            "The installed manifest ID does not match its installed file name",
        )
        .field("id"));
    }
    let (references, references_error) = references_or_error(store);
    let mut summary = source.summary();
    summary["valid"] = json!(true);
    summary["path"] = json!(path);
    Ok(json!({
        "source": summary,
        "providers": references.get(id).cloned().unwrap_or_default(),
        "references_error": references_error,
    }))
}

fn validate(path: &str) -> Result<Value> {
    match Source::from_path(Path::new(path)) {
        Ok(source) => Ok(json!({
            "validation": {
                "valid": true,
                "errors": [],
                "source": source.summary(),
            }
        })),
        Err(error) => Ok(json!({
            "_code": "invalid_usage_source",
            "_status": "blocked",
            "validation": {
                "valid": false,
                "errors": [{"code":if error.code=="usage_source_unavailable"{"invalid_usage_source"}else{error.code.as_str()},"message":error.message,"field":error.field}],
                "source": Value::Null,
            },
            "blockers": [{"code":"invalid_usage_source","message":"The usage source manifest is invalid."}],
        })),
    }
}

fn add(store: &Store, request: &crate::Request) -> Result<Value> {
    let path = Path::new(crate::operations::operand(request, 0)?);
    let (source, bytes) = load_manifest(path).map_err(|error| {
        if error.code == "usage_source_unavailable" {
            Error::new(
                "invalid_arguments",
                "The usage source manifest cannot be read",
            )
            .field("PATH")
        } else {
            error
        }
    })?;
    let replacement = crate::operations::arg(request, "replace") == Some("true");
    let _configuration = if request.dry_run {
        None
    } else {
        Some(store.lock("configuration")?)
    };
    let destination = Source::checked_path(store, &source.id)?;
    let existing = destination.exists();
    if existing && !replacement {
        return Err(Error::new(
            "invalid_arguments",
            "The usage source plugin is already installed; use --replace to replace an unreferenced plugin",
        )
        .field("replace"));
    }
    if existing && replacement {
        let references = references(store)?;
        if references
            .get(&source.id)
            .is_some_and(|providers| !providers.is_empty())
        {
            return Err(referenced_error(&source.id, &references));
        }
    }
    let previous = existing.then(|| {
        Source::from_path(&destination)
            .ok()
            .map(|value| value.summary())
    });
    if !request.dry_run {
        crate::storage::atomic_write(&destination, &bytes)?;
    }
    Ok(json!({
        "install": {
            "dry_run": request.dry_run,
            "installed": {"id": source.id, "version": source.version, "path": destination},
            "replaced": existing,
            "previous": previous.flatten(),
        }
    }))
}

fn remove(store: &Store, request: &crate::Request) -> Result<Value> {
    let id = crate::operations::operand(request, 0)?;
    let _configuration = if request.dry_run {
        None
    } else {
        Some(store.lock("configuration")?)
    };
    if !valid_id(id) {
        return Err(Error::new("invalid_arguments", "Invalid usage source plugin ID").field("id"));
    }
    let path = Source::checked_path(store, id)?;
    if !path.exists() {
        return Err(Error::new(
            "unknown_resource",
            "The usage source plugin is not installed",
        )
        .field("id"));
    }
    let references = references(store)?;
    if references
        .get(id)
        .is_some_and(|providers| !providers.is_empty())
    {
        return Err(referenced_error(id, &references));
    }
    let version = Source::from_path(&path).ok().map(|source| source.version);
    if !request.dry_run {
        std::fs::remove_file(&path).map_err(|_| {
            Error::new(
                "usage_source_unavailable",
                "The usage source manifest could not be removed",
            )
            .field("id")
        })?;
    }
    Ok(json!({
        "remove": {
            "dry_run": request.dry_run,
            "removed": {"id": id, "version": version},
            "references": [],
        }
    }))
}

fn references_or_error(store: &Store) -> (BTreeMap<String, Vec<String>>, Value) {
    match references(store) {
        Ok(references) => (references, Value::Null),
        Err(error) => (
            BTreeMap::new(),
            json!({"code": error.code, "message": error.message}),
        ),
    }
}

fn references(store: &Store) -> Result<BTreeMap<String, Vec<String>>> {
    let config = crate::config::load(store)?.config;
    let mut references: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (provider, value) in &config.providers {
        if let Some(declaration) = &value.usage_source {
            references
                .entry(declaration.plugin.clone())
                .or_default()
                .push(provider.clone());
        }
    }
    for providers in references.values_mut() {
        providers.sort();
    }
    Ok(references)
}

fn referenced_error(id: &str, references: &BTreeMap<String, Vec<String>>) -> Error {
    let providers = references.get(id).cloned().unwrap_or_default();
    let mut error = Error::new(
        "referenced_resource",
        "The usage source plugin is referenced by a provider declaration",
    )
    .field("id");
    error.affected = providers
        .into_iter()
        .map(|id| crate::ResourceRef {
            kind: "provider".into(),
            id: Some(id),
            scope: None,
        })
        .collect();
    error
}

/// Newest plugin-sourced reading for one provider, if the usage store exists.
pub(crate) fn latest_reading(store: &Store, provider: &str) -> Option<Value> {
    let connection = crate::usage::ledger::open_read(store).ok()??;
    let mut statement = connection
        .prepare(
            "SELECT observed_at_ms, provider, binding, scope_window, basis, percent,
                    counters, unit, source, access_state, reset, freshness
             FROM allowance_reading
             WHERE provider = ?1 AND source LIKE 'plugin:%'
             ORDER BY observed_at_ms DESC, id DESC LIMIT 1",
        )
        .ok()?;
    statement
        .query_row([provider], |row| {
            let counters: Option<String> = row.get(6)?;
            let reset: String = row.get(10)?;
            Ok(json!({
                "observed_at_ms": row.get::<_, i64>(0)?,
                "provider": row.get::<_, String>(1)?,
                "binding": row.get::<_, String>(2)?,
                "window": row.get::<_, String>(3)?,
                "basis": row.get::<_, String>(4)?,
                "percent": row.get::<_, Option<String>>(5)?,
                "counters": counters.as_deref().and_then(|value| serde_json::from_str::<Value>(value).ok()),
                "unit": row.get::<_, Option<String>>(7)?,
                "source": row.get::<_, String>(8)?,
                "source_kind": "plugin",
                "access_state": row.get::<_, Option<String>>(9)?,
                "reset": serde_json::from_str::<Value>(&reset).unwrap_or(Value::Null),
                "freshness": row.get::<_, Option<String>>(11)?,
            }))
        })
        .ok()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    schema: String,
    id: String,
    version: String,
    title: Option<String>,
    description: Option<String>,
    reference: Option<String>,
    window: String,
    basis: String,
    unit: Option<String>,
    status: Option<String>,
    extract: BTreeMap<String, RawSelector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSelector {
    from: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

impl RawManifest {
    fn validate(self) -> Result<Source> {
        if self.schema != "tmax.usage-source/1" {
            return Err(field_error("schema"));
        }
        if !valid_id(&self.id) {
            return Err(field_error("id"));
        }
        if !valid_version(&self.version) {
            return Err(field_error("version"));
        }
        for (value, field) in [
            (self.title.as_deref(), "title"),
            (self.description.as_deref(), "description"),
        ] {
            if value.is_some_and(|value| value.len() > 1024 || has_control(value)) {
                return Err(field_error(field));
            }
        }
        if let Some(reference) = &self.reference
            && !valid_reference(reference)
        {
            return Err(field_error("reference"));
        }
        if self.window.is_empty() || self.window.len() > 64 || has_control(&self.window) {
            return Err(field_error("window"));
        }
        let basis = Basis::from_manifest(&self.basis).ok_or_else(|| field_error("basis"))?;
        let status = match self.status.as_deref() {
            None | Some("success") => Status::Success,
            Some("any") => Status::Any,
            Some(_) => return Err(field_error("status")),
        };
        match basis {
            Basis::Credit => {
                if self
                    .unit
                    .as_deref()
                    .is_none_or(|unit| unit.is_empty() || unit.len() > 64 || has_control(unit))
                {
                    return Err(field_error("unit"));
                }
                if self.extract.contains_key("percent") {
                    return Err(field_error("extract.percent"));
                }
                if !self.extract.contains_key("remaining") && !self.extract.contains_key("used") {
                    return Err(field_error("extract"));
                }
            }
            Basis::RemainingPercent | Basis::ConsumedPercent => {
                if self.unit.is_some() {
                    return Err(field_error("unit"));
                }
                if self.extract.len() != 1 || !self.extract.contains_key("percent") {
                    return Err(field_error("extract"));
                }
            }
        }
        if self.extract.is_empty() || self.extract.len() > MAX_SELECTORS {
            return Err(field_error("extract"));
        }
        let mut selectors = BTreeMap::new();
        let mut headers = std::collections::BTreeSet::new();
        for (field, selector) in &self.extract {
            if !matches!(field.as_str(), "remaining" | "used" | "total" | "percent") {
                return Err(field_error(&format!("extract.{field}")));
            }
            if selector.from != "header"
                || selector.kind != "exact_decimal"
                || !valid_header_name(&selector.name)
                || denied_header(&selector.name)
            {
                return Err(field_error(&format!("extract.{field}")));
            }
            if !headers.insert(selector.name.clone()) {
                return Err(field_error(&format!("extract.{field}.name")));
            }
            selectors.insert(field.clone(), selector.name.clone());
        }
        if headers.len() > MAX_HEADERS {
            return Err(field_error("extract"));
        }
        Ok(Source {
            id: self.id,
            version: self.version,
            title: self.title,
            description: self.description,
            reference: self.reference,
            window: self.window,
            basis,
            unit: self.unit,
            status,
            selectors,
        })
    }
}

fn field_error(field: &str) -> Error {
    Error::new(
        "invalid_usage_source",
        "The usage source manifest has an unknown or invalid field",
    )
    .field(field)
}

fn has_control(value: &str) -> bool {
    value.chars().any(char::is_control)
}

pub(crate) fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(crate) fn valid_version(value: &str) -> bool {
    if value.is_empty() || value.len() > 128 {
        return false;
    }
    let (without_build, build) = match value.split_once('+') {
        Some((without_build, build)) => (without_build, Some(build)),
        None => (value, None),
    };
    let (core, prerelease) = match without_build.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (without_build, None),
    };
    let parts: Vec<_> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
        })
    {
        return false;
    }
    if prerelease.is_some_and(|value| !valid_version_identifiers(value, true))
        || build.is_some_and(|value| !valid_version_identifiers(value, false))
    {
        return false;
    }
    true
}

fn valid_version_identifiers(value: &str, numeric_no_leading_zero: bool) -> bool {
    !value.is_empty()
        && value.split('.').all(|identifier| {
            !identifier.is_empty()
                && identifier
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !(numeric_no_leading_zero
                    && identifier.len() > 1
                    && identifier.bytes().all(|byte| byte.is_ascii_digit())
                    && identifier.starts_with('0'))
        })
}

fn valid_reference(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
    })
}

fn valid_header_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.bytes().all(|byte| !byte.is_ascii_uppercase())
        && HeaderName::from_bytes(value.as_bytes()).is_ok()
}

fn denied_header(value: &str) -> bool {
    DENIED_HEADERS.contains(&value)
        || value.ends_with("-request-id")
        || value.ends_with("-correlation-id")
        || value.ends_with("-session-id")
        || value.ends_with("-auth-token")
        || value.contains("secret")
        || value.contains("password")
}

fn normalize_decimal(value: &str) -> Option<String> {
    if value.is_empty() || value.len() > 64 || value.starts_with('.') || value.ends_with('.') {
        return None;
    }
    let mut dots = 0;
    let mut digits = 0;
    for byte in value.bytes() {
        match byte {
            b'.' => {
                dots += 1;
                if dots > 1 {
                    return None;
                }
            }
            byte if byte.is_ascii_digit() => digits += 1,
            _ => return None,
        }
    }
    if digits == 0 {
        return None;
    }
    let (integer, fraction) = value.split_once('.').unwrap_or((value, ""));
    let integer = integer.trim_start_matches('0');
    let integer = if integer.is_empty() { "0" } else { integer };
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        Some(integer.to_owned())
    } else {
        Some(format!("{integer}.{fraction}"))
    }
}

fn decimal_parts(value: &str) -> (&str, &str) {
    value.split_once('.').unwrap_or((value, ""))
}

fn decimal_cmp(left: &str, right: &str) -> Ordering {
    let (left_integer, left_fraction) = decimal_parts(left);
    let (right_integer, right_fraction) = decimal_parts(right);
    let integer = left_integer
        .len()
        .cmp(&right_integer.len())
        .then_with(|| left_integer.cmp(right_integer));
    if integer != Ordering::Equal {
        return integer;
    }
    let width = left_fraction.len().max(right_fraction.len());
    let left_fraction = format!("{left_fraction:0<width$}");
    let right_fraction = format!("{right_fraction:0<width$}");
    left_fraction.cmp(&right_fraction)
}

fn decimal_is_zero(value: &str) -> bool {
    value.bytes().all(|byte| byte == b'0' || byte == b'.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn manifest() -> &'static str {
        r#"
schema = "tmax.usage-source/1"
id = "openkodo-credits"
version = "1.0.0"
title = "OpenKodo credit headers"
window = "credits"
basis = "credit"
unit = "micro-credit"

[extract]
remaining = { from = "header", name = "x-openkodo-credits-remaining-micros", type = "exact_decimal" }
used = { from = "header", name = "x-openkodo-credits-used-micros", type = "exact_decimal" }
"#
    }

    fn headers() -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-openkodo-credits-remaining-micros",
            HeaderValue::from_static("249999896"),
        );
        headers.insert(
            "x-openkodo-credits-used-micros",
            HeaderValue::from_static("14"),
        );
        headers
    }

    #[test]
    fn openkodo_manifest_extracts_a_reading() {
        let source = Source::from_text(manifest()).unwrap();
        assert_eq!(source.identity(), "plugin:openkodo-credits@1.0.0");
        let observed = Utc::now();
        let Some(Extraction::Reading(reading)) = source.extract(
            "openkodo",
            "identity",
            "authorization",
            200,
            &headers(),
            observed,
        ) else {
            panic!("reading");
        };
        assert_eq!(reading.provider, "openkodo");
        assert_eq!(reading.basis, "credit");
        assert_eq!(reading.window, "credits");
        assert_eq!(reading.unit.as_deref(), Some("micro-credit"));
        assert_eq!(reading.source, "plugin:openkodo-credits@1.0.0");
        assert_eq!(reading.access_state.as_deref(), Some("unknown"));
        let counters: Value = serde_json::from_str(reading.counters.as_deref().unwrap()).unwrap();
        assert_eq!(counters["remaining"], "249999896");
        assert_eq!(counters["used"], "14");
        assert_eq!(reading.observed_at_ms, observed.timestamp_millis());
    }

    #[test]
    fn status_filter_and_missing_evidence_are_distinct() {
        let source = Source::from_text(manifest()).unwrap();
        assert!(
            source
                .extract("p", "i", "a", 500, &headers(), Utc::now())
                .is_none()
        );
        let Some(Extraction::Missing) =
            source.extract("p", "i", "a", 200, &HeaderMap::new(), Utc::now())
        else {
            panic!("missing");
        };
    }

    #[test]
    fn malformed_numeric_evidence_fails_closed() {
        let source = Source::from_text(manifest()).unwrap();
        let mut headers = headers();
        headers.insert(
            "x-openkodo-credits-remaining-micros",
            HeaderValue::from_static("lots"),
        );
        let Some(Extraction::Missing) = source.extract("p", "i", "a", 200, &headers, Utc::now())
        else {
            panic!("missing");
        };
    }

    #[test]
    fn manifest_rejects_sensitive_headers_and_inconsistent_fields() {
        let sensitive = manifest().replace("x-openkodo-credits-remaining-micros", "cookie");
        assert!(Source::from_text(&sensitive).is_err());
        let request_id = manifest().replace(
            "x-openkodo-credits-remaining-micros",
            "x-openkodo-request-id",
        );
        assert!(Source::from_text(&request_id).is_err());
        let missing_unit = manifest().replace("unit = \"micro-credit\"\n", "");
        assert!(Source::from_text(&missing_unit).is_err());
        let percent_with_unit = r#"
schema = "tmax.usage-source/1"
id = "p"
version = "1.0.0"
window = "w"
basis = "remaining_percent"
unit = "percent"
[extract]
percent = { from = "header", name = "x-percent", type = "exact_decimal" }
"#;
        assert!(Source::from_text(percent_with_unit).is_err());
    }

    #[test]
    fn counters_respect_total_bounds() {
        let source = Source::from_text(
            r#"
schema = "tmax.usage-source/1"
id = "p"
version = "1.0.0"
window = "w"
basis = "credit"
unit = "credits"
[extract]
remaining = { from = "header", name = "x-remaining", type = "exact_decimal" }
total = { from = "header", name = "x-total", type = "exact_decimal" }
"#,
        )
        .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-remaining", HeaderValue::from_static("11"));
        headers.insert("x-total", HeaderValue::from_static("10"));
        assert!(matches!(
            source.extract("p", "i", "a", 200, &headers, Utc::now()),
            Some(Extraction::Missing)
        ));
    }

    #[test]
    fn decimal_helpers_normalize_and_compare_exactly() {
        assert_eq!(normalize_decimal("000.0100").as_deref(), Some("0.01"));
        assert_eq!(normalize_decimal("100."), None);
        assert_eq!(decimal_cmp("10.0", "9.99"), Ordering::Greater);
        assert_eq!(decimal_cmp("1.20", "1.2"), Ordering::Equal);
        assert!(decimal_is_zero("00.00"));
    }

    #[test]
    fn versions_follow_strict_semver_shape() {
        for valid in ["1.0.0", "1.2.3-alpha.1", "1.0.0+build.1"] {
            assert!(valid_version(valid), "{valid}");
        }
        for invalid in ["1", "1.0", "01.0.0", "1.0.0-", "1.0.0+", "1.0.0-01"] {
            assert!(!valid_version(invalid), "{invalid}");
        }
    }

    fn source_request(command: &[&str], operands: &[&str]) -> crate::Request {
        crate::Request {
            command: command.iter().map(|value| (*value).to_owned()).collect(),
            operands: operands.iter().map(|value| (*value).to_owned()).collect(),
            arguments: BTreeMap::new(),
            dry_run: false,
            if_revision: None,
        }
    }

    #[cfg(unix)]
    #[test]
    fn manifest_reader_rejects_a_fifo_without_blocking() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("manifest.fifo");
        let c_path = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        assert!(Source::from_path(&path).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn installed_source_directory_symlink_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().join("home"));
        std::fs::create_dir_all(&store.root).unwrap();
        let outside = directory.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, store.root.join(DIRECTORY)).unwrap();
        assert!(Source::checked_path(&store, "openkodo-credits").is_err());
    }

    #[test]
    fn source_commands_install_inspect_and_respect_provider_references() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let manifest_path = directory.path().join("openkodo-credits.toml");
        std::fs::write(&manifest_path, manifest()).unwrap();
        let added = handle(
            &store,
            &source_request(
                &["usage", "source", "add"],
                &[manifest_path.to_str().unwrap()],
            ),
        )
        .unwrap();
        assert_eq!(added["install"]["installed"]["id"], "openkodo-credits");
        let listed = handle(&store, &source_request(&["usage", "source", "list"], &[])).unwrap();
        assert_eq!(listed["sources"][0]["valid"], true);
        let inspected = handle(
            &store,
            &source_request(&["usage", "source", "inspect"], &["openkodo-credits"]),
        )
        .unwrap();
        assert_eq!(inspected["source"]["basis"], "credit");

        store
            .write_raw(
                "tmax.toml",
                b"version=2\n[providers.p]\nintegration='custom'\n[providers.p.endpoints]\nchat-completions='http://127.0.0.1:9/v1'\n[providers.p.usage_source]\nplugin='openkodo-credits'\nversion='1.0.0'\n",
            )
            .unwrap();
        let blocked = handle(
            &store,
            &source_request(&["usage", "source", "remove"], &["openkodo-credits"]),
        )
        .unwrap_err();
        assert_eq!(blocked.code, "referenced_resource");
        store
            .write_raw(
                "tmax.toml",
                b"version=2\n[providers.p]\nintegration='custom'\n[providers.p.endpoints]\nchat-completions='http://127.0.0.1:9/v1'\n",
            )
            .unwrap();
        handle(
            &store,
            &source_request(&["usage", "source", "remove"], &["openkodo-credits"]),
        )
        .unwrap();
        assert!(
            !Source::checked_path(&store, "openkodo-credits")
                .unwrap()
                .exists()
        );
    }

    #[test]
    fn source_validate_reports_invalid_manifests_without_installing() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::at(directory.path().into());
        let manifest_path = directory.path().join("bad.toml");
        std::fs::write(
            &manifest_path,
            manifest().replace("unit = \"micro-credit\"\n", ""),
        )
        .unwrap();
        let data = handle(
            &store,
            &source_request(
                &["usage", "source", "validate"],
                &[manifest_path.to_str().unwrap()],
            ),
        )
        .unwrap();
        assert_eq!(data["validation"]["valid"], false);
        assert_eq!(data["_code"], "invalid_usage_source");
        assert!(!store.root.join(DIRECTORY).exists());
    }
}
