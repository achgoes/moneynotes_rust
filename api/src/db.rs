use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_postgres::{Client, NoTls};

#[derive(Clone)]
pub struct AppState {
    pub database_url: String,
    pub db_client: Arc<RwLock<Option<Arc<Client>>>>,
    pub sessions: Arc<RwLock<HashMap<String, SessionUser>>>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SessionUser {
    pub id: i64,
    pub username: String,
    pub role: String,
}

#[derive(Clone, Copy, Debug)]
pub enum Wallet {
    Utama,
    Bri,
    Dana,
}

impl Wallet {
    pub fn from_str(raw: Option<&str>) -> Self {
        match raw.unwrap_or("utama").to_ascii_lowercase().as_str() {
            "bri" => Wallet::Bri,
            "dana" => Wallet::Dana,
            _ => Wallet::Utama,
        }
    }

    pub fn keuangan_table(self) -> &'static str {
        match self {
            Wallet::Utama => "keuangan",
            Wallet::Bri => "keuangan_bri",
            Wallet::Dana => "keuangan_dana",
        }
    }

    pub fn pinjam_table(self) -> &'static str {
        match self {
            Wallet::Utama => "pinjam",
            Wallet::Bri => "pinjam_bri",
            Wallet::Dana => "pinjam_dana",
        }
    }
}

impl AppState {
    pub fn new(database_url: String) -> Self {
        Self {
            database_url,
            db_client: Arc::new(RwLock::new(None)),
            sessions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get_client(&self) -> Result<Arc<Client>, String> {
        {
            let guard = self.db_client.read().await;
            if let Some(client) = &*guard {
                if !client.is_closed() {
                    return Ok(Arc::clone(client));
                }
            }
        }

        let mut write_guard = self.db_client.write().await;
        if let Some(client) = &*write_guard {
            if !client.is_closed() {
                return Ok(Arc::clone(client));
            }
        }

        let (client, connection) = tokio_postgres::connect(&self.database_url, NoTls)
            .await
            .map_err(|e| format!("Gagal terhubung ke PostgreSQL: {e}"))?;

        tokio::spawn(async move {
            if let Err(e) = connection.await {
                eprintln!("PostgreSQL connection error: {e}");
            }
        });

        let arc_client = Arc::new(client);
        *write_guard = Some(Arc::clone(&arc_client));
        Ok(arc_client)
    }
}
