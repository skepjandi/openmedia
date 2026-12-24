use super::store::{OutboxRow, SinkConfig, SinkKind, SinkState};
use crate::{
    error::{Error, Result},
    secrets::SecretStore,
};
use serde::Serialize;
use uuid::Uuid;

pub const OUTBOX_BATCH: u32 = 100;

pub trait Transport: Sync {
    async fn secret(&self, id: Uuid) -> Result<zeroize::Zeroizing<String>>;
    async fn send(&self, sink: &SinkState, rows: &[OutboxRow], secret: &str) -> Result<()>;
    async fn test(&self, sink: &SinkConfig, secret: &str) -> Result<()>;
}

pub async fn deliver_one<T: Transport>(
    sink: &SinkState,
    rows: &[OutboxRow],
    transport: &T,
) -> Result<()> {
    let secret = transport.secret(sink.secret_id).await?;
    transport.send(sink, rows, &secret).await
}

pub fn validate_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('A'..='Z' | 'a'..='z' | '_'))
        && value.len() <= 63
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_')
}

pub fn validate_config(config: &SinkConfig) -> Result<()> {
    if config.kind == SinkKind::Http {
        let endpoint = url::Url::parse(&config.host)
            .map_err(|_| Error::Collector("sink address must be an HTTPS URL".into()))?;
        if endpoint.scheme() != "https"
            || endpoint.host_str().is_none()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.fragment().is_some()
            || endpoint.query().is_some()
        {
            return Err(Error::Collector(
                "sink address must be an HTTPS URL without embedded credentials".into(),
            ));
        }
        if config
            .header_name
            .as_deref()
            .is_some_and(|name| reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_err())
        {
            return Err(Error::Collector("sink header name is invalid".into()));
        }
    } else {
        if !validate_identifier(&config.table) {
            return Err(Error::Collector(
                "database table must be a valid SQL identifier".into(),
            ));
        }
        if config.host.is_empty()
            || config
                .host
                .chars()
                .any(|char| matches!(char, '/' | '@' | '?' | '#'))
        {
            return Err(Error::Collector("database host is invalid".into()));
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PostSample<'a> {
    collector_id: &'a str,
    entity_key: &'a str,
    field: &'a str,
    at: i64,
    value: &'a super::value::Value,
}

pub struct NetworkTransport<'a> {
    pub secrets: &'a dyn SecretStore,
}

impl Transport for NetworkTransport<'_> {
    async fn secret(&self, id: Uuid) -> Result<zeroize::Zeroizing<String>> {
        Ok(self.secrets.get(id)?.unwrap_or_default())
    }
    async fn send(&self, sink: &SinkState, rows: &[OutboxRow], secret: &str) -> Result<()> {
        validate_config(&sink.config)?;
        match sink.config.kind {
            SinkKind::Http => send_http(&sink.config, rows, secret).await,
            SinkKind::Postgres => {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                {
                    within(DATABASE_TIMEOUT, send_postgres(&sink.config, rows, secret)).await
                }
                #[cfg(any(target_os = "ios", target_os = "android"))]
                {
                    Err(Error::Collector(
                        "database sinks are unavailable on mobile".into(),
                    ))
                }
            }
            SinkKind::Mysql => {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                {
                    within(DATABASE_TIMEOUT, send_mysql(&sink.config, rows, secret)).await
                }
                #[cfg(any(target_os = "ios", target_os = "android"))]
                {
                    Err(Error::Collector(
                        "database sinks are unavailable on mobile".into(),
                    ))
                }
            }
        }
    }

    async fn test(&self, sink: &SinkConfig, secret: &str) -> Result<()> {
        validate_config(sink)?;
        match sink.kind {
            SinkKind::Http => test_http(sink, secret).await,
            SinkKind::Postgres => {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                {
                    within(DATABASE_TIMEOUT, test_postgres(sink, secret)).await
                }
                #[cfg(any(target_os = "ios", target_os = "android"))]
                {
                    Err(Error::Collector(
                        "database sinks are unavailable on mobile".into(),
                    ))
                }
            }
            SinkKind::Mysql => {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                {
                    within(DATABASE_TIMEOUT, test_mysql(sink, secret)).await
                }
                #[cfg(any(target_os = "ios", target_os = "android"))]
                {
                    Err(Error::Collector(
                        "database sinks are unavailable on mobile".into(),
                    ))
                }
            }
        }
    }
}

async fn send_http(config: &SinkConfig, rows: &[OutboxRow], secret: &str) -> Result<()> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|_| Error::Collector("sink request could not be prepared".into()))?;
    let body: Vec<PostSample<'_>> = rows
        .iter()
        .map(|row| PostSample {
            collector_id: &row.collector_id,
            entity_key: &row.key,
            field: &row.field,
            at: row.at,
            value: &row.value,
        })
        .collect();
    let mut request = client.post(&config.host).json(&body);
    if let Some(name) = &config.header_name {
        let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| Error::Collector("sink header name is invalid".into()))?;
        let value = reqwest::header::HeaderValue::from_str(secret)
            .map_err(|_| Error::Collector("sink credential is invalid".into()))?;
        request = request.header(name, value);
    }
    let response = request
        .send()
        .await
        .map_err(|_| Error::Collector("sink delivery failed".into()))?;
    if !response.status().is_success() {
        return Err(Error::Collector("sink delivery failed".into()));
    }
    Ok(())
}

async fn test_http(config: &SinkConfig, secret: &str) -> Result<()> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|_| Error::Collector("sink request could not be prepared".into()))?;
    let mut request = client.head(&config.host);
    if let Some(name) = &config.header_name {
        request = request.header(
            reqwest::header::HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| Error::Collector("sink header name is invalid".into()))?,
            reqwest::header::HeaderValue::from_str(secret)
                .map_err(|_| Error::Collector("sink credential is invalid".into()))?,
        );
    }
    let response = request
        .send()
        .await
        .map_err(|_| Error::Collector("sink connection failed".into()))?;
    let status = response.status();
    // Many webhooks answer `POST` only: refusing the method means the address is there.
    let post_only = matches!(
        status,
        reqwest::StatusCode::METHOD_NOT_ALLOWED | reqwest::StatusCode::NOT_IMPLEMENTED
    );
    if !status.is_success() && !post_only {
        return Err(Error::Collector("sink connection failed".into()));
    }
    Ok(())
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
const DATABASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn within<T>(limit: std::time::Duration, work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or_else(|_| Err(Error::Collector("database sink timed out".into())))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn send_postgres(config: &SinkConfig, rows: &[OutboxRow], password: &str) -> Result<()> {
    use sqlx::{
        Connection,
        postgres::{PgConnectOptions, PgConnection, PgSslMode},
    };
    let options = PgConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .database(&config.database)
        .username(&config.username)
        .password(password)
        .ssl_mode(PgSslMode::Require);
    let mut connection = PgConnection::connect_with(&options)
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))?;
    let mut tx = connection
        .begin()
        .await
        .map_err(|_| Error::Collector("database sink write failed".into()))?;
    for row in rows {
        let sql = format!(
            "INSERT INTO \"{}\" (collector_id, entity_key, field, at, num, text) VALUES ($1, $2, $3, $4, $5, $6)",
            config.table
        );
        let (num, text) = split_value(&row.value);
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(&row.collector_id)
            .bind(&row.key)
            .bind(&row.field)
            .bind(row.at)
            .bind(num)
            .bind(text)
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Collector("database sink write failed".into()))?;
    }
    tx.commit()
        .await
        .map_err(|_| Error::Collector("database sink write failed".into()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn test_postgres(config: &SinkConfig, password: &str) -> Result<()> {
    use sqlx::{
        Connection,
        postgres::{PgConnectOptions, PgConnection, PgSslMode},
    };
    let options = PgConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .database(&config.database)
        .username(&config.username)
        .password(password)
        .ssl_mode(PgSslMode::Require);
    PgConnection::connect_with(&options)
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))?
        .close()
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn send_mysql(config: &SinkConfig, rows: &[OutboxRow], password: &str) -> Result<()> {
    use sqlx::{
        Connection,
        mysql::{MySqlConnectOptions, MySqlConnection, MySqlSslMode},
    };
    let options = MySqlConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .database(&config.database)
        .username(&config.username)
        .password(password)
        .ssl_mode(MySqlSslMode::Required);
    let mut connection = MySqlConnection::connect_with(&options)
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))?;
    let mut tx = connection
        .begin()
        .await
        .map_err(|_| Error::Collector("database sink write failed".into()))?;
    for row in rows {
        let sql = format!(
            "INSERT INTO `{}` (collector_id, entity_key, field, at, num, text) VALUES (?, ?, ?, ?, ?, ?)",
            config.table
        );
        let (num, text) = split_value(&row.value);
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
            .bind(&row.collector_id)
            .bind(&row.key)
            .bind(&row.field)
            .bind(row.at)
            .bind(num)
            .bind(text)
            .execute(&mut *tx)
            .await
            .map_err(|_| Error::Collector("database sink write failed".into()))?;
    }
    tx.commit()
        .await
        .map_err(|_| Error::Collector("database sink write failed".into()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn test_mysql(config: &SinkConfig, password: &str) -> Result<()> {
    use sqlx::{
        Connection,
        mysql::{MySqlConnectOptions, MySqlConnection, MySqlSslMode},
    };
    let options = MySqlConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .database(&config.database)
        .username(&config.username)
        .password(password)
        .ssl_mode(MySqlSslMode::Required);
    MySqlConnection::connect_with(&options)
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))?
        .close()
        .await
        .map_err(|_| Error::Collector("database sink connection failed".into()))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn split_value(value: &super::value::Value) -> (Option<f64>, Option<&str>) {
    match value {
        super::value::Value::Num(num) => (Some(*num), None),
        super::value::Value::Bool(flag) => (Some(f64::from(u8::from(*flag))), None),
        super::value::Value::Text(text) => (None, Some(text)),
    }
}

pub fn new_secret_id() -> Uuid {
    Uuid::new_v4()
}

#[cfg(test)]
mod tests {
    use super::super::store::Store;
    use super::*;

    fn config(kind: SinkKind) -> SinkConfig {
        SinkConfig {
            id: Uuid::new_v4(),
            collector_id: "test".into(),
            kind,
            host: if kind == SinkKind::Http {
                "https://example.com/collect".into()
            } else {
                "db.example".into()
            },
            port: 443,
            database: "metrics".into(),
            username: "writer".into(),
            table: "samples".into(),
            fields: Vec::new(),
            include_sensitive: false,
            header_name: Some("Authorization".into()),
        }
    }

    #[test]
    fn table_identifiers_are_strict_and_database_config_refuses_plaintext_urls() {
        assert!(validate_identifier("_valid19"));
        assert!(!validate_identifier("bad-name"));
        assert!(!validate_identifier("a; DROP TABLE samples"));
        assert!(!validate_identifier(&format!("a{}", "b".repeat(63))));
        let mut db_config = config(SinkKind::Postgres);
        db_config.host = "db.example?sslmode=disable".into();
        assert!(validate_config(&db_config).is_err());
        let mut http = config(SinkKind::Http);
        http.host = "http://example.com/collect".into();
        assert!(validate_config(&http).is_err());
    }

    #[test]
    fn saved_sink_json_excludes_the_credential() {
        let store = Store::in_memory().unwrap();
        let config = config(SinkKind::Http);
        let secret_id = Uuid::new_v4();
        let secrets = crate::secrets::MemoryStore::default();
        crate::secrets::SecretStore::set(&secrets, secret_id, "private-token-from-input").unwrap();
        store.save_sink(&config, secret_id).unwrap();
        let saved = serde_json::to_string(&store.sinks().unwrap()).unwrap();
        assert!(!saved.contains("private-token-from-input"));
        assert!(secrets.get(secret_id).unwrap().is_some());
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    #[tokio::test]
    async fn silent_postgres_server_fails_at_the_deadline() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut sink = config(SinkKind::Postgres);
        sink.host = "127.0.0.1".into();
        sink.port = listener.local_addr().unwrap().port();
        let outcome = within(
            std::time::Duration::from_millis(200),
            test_postgres(&sink, "secret"),
        )
        .await;
        assert!(
            matches!(outcome, Err(Error::Collector(message)) if message == "database sink timed out")
        );
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    #[tokio::test]
    async fn silent_mysql_server_fails_at_the_deadline() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut sink = config(SinkKind::Mysql);
        sink.host = "127.0.0.1".into();
        sink.port = listener.local_addr().unwrap().port();
        let outcome = within(
            std::time::Duration::from_millis(200),
            test_mysql(&sink, "secret"),
        )
        .await;
        assert!(
            matches!(outcome, Err(Error::Collector(message)) if message == "database sink timed out")
        );
    }
}
