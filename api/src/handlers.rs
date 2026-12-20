use crate::db::{AppState, SessionUser, Wallet};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

type ApiResult<T> = Result<T, (StatusCode, Json<ErrorBody>)>;

#[derive(Serialize)]
pub struct ErrorBody {
    pub error: String,
}

fn err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ErrorBody>) {
    (status, Json(ErrorBody { error: msg.into() }))
}

fn extract_token(headers: &HeaderMap) -> Option<String> {
    let auth = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
    auth.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

async fn require_user(state: &AppState, headers: &HeaderMap) -> ApiResult<SessionUser> {
    let token = extract_token(headers).ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Sesi tidak ditemukan. Silakan login."))?;
    let guard = state.sessions.read().await;
    guard
        .get(&token)
        .cloned()
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Sesi berakhir. Silakan login ulang."))
}

async fn require_admin(state: &AppState, headers: &HeaderMap) -> ApiResult<SessionUser> {
    let user = require_user(state, headers).await?;
    if !user.role.eq_ignore_ascii_case("admin") {
        return Err(err(StatusCode::FORBIDDEN, "Hanya admin yang diizinkan mengakses menu ini."));
    }
    Ok(user)
}

fn jakarta_ymd() -> (i32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 7 * 3600;
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32)
}

#[derive(Serialize)]
pub struct ServerNowResponse {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub timezone: &'static str,
}

pub async fn server_now() -> Json<ServerNowResponse> {
    let (year, month, day) = jakarta_ymd();
    Json(ServerNowResponse {
        year,
        month,
        day,
        timezone: "Asia/Jakarta",
    })
}

fn days_in_month(year: i32, month: i32) -> usize {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn validate_ymd(raw: &str) -> Result<(i32, i32, i32), (StatusCode, Json<ErrorBody>)> {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return Err(err(StatusCode::BAD_REQUEST, "Format tanggal harus YYYY-MM-DD"));
    }
    let y: i32 = parts[0].parse().map_err(|_| err(StatusCode::BAD_REQUEST, "Tahun tidak valid"))?;
    let m: i32 = parts[1].parse().map_err(|_| err(StatusCode::BAD_REQUEST, "Bulan tidak valid"))?;
    let d: i32 = parts[2].parse().map_err(|_| err(StatusCode::BAD_REQUEST, "Tanggal tidak valid"))?;
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) as i32 {
        return Err(err(StatusCode::BAD_REQUEST, "Tanggal tidak valid"));
    }
    Ok((y, m, d))
}

fn validate_keuangan_kind(raw: &str) -> Result<bool, (StatusCode, Json<ErrorBody>)> {
    if raw.eq_ignore_ascii_case("masuk") {
        Ok(true)
    } else if raw.eq_ignore_ascii_case("keluar") {
        Ok(false)
    } else {
        Err(err(StatusCode::BAD_REQUEST, "Jenis transaksi harus 'masuk' atau 'keluar'."))
    }
}

fn validate_asal_pinjam(raw: &str) -> Result<(), (StatusCode, Json<ErrorBody>)> {
    const ALLOWED: [&str; 7] = [
        "Orang",
        "Bank Jago",
        "Bank BCA",
        "Bank SeaBank",
        "Bank BRI",
        "DANA",
        "GoPay",
    ];
    if ALLOWED.contains(&raw) {
        Ok(())
    } else {
        Err(err(StatusCode::BAD_REQUEST, "Asal pinjam tidak valid"))
    }
}

#[derive(Deserialize)]
pub struct AuthPayload {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub user: SessionUser,
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<AuthPayload>,
) -> ApiResult<Json<LoginResponse>> {
    let username = payload.username.trim().to_string();
    if username.is_empty() || payload.password.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Username dan password wajib diisi."));
    }

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let row_opt = client
        .query_opt(
            "SELECT id, username, role, (password_hash = crypt($2, password_hash)) AS ok FROM users WHERE LOWER(username) = LOWER($1)",
            &[&username, &payload.password],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query gagal: {e}")))?;

    let row = row_opt.ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Username tidak ditemukan."))?;
    let ok: bool = row.get("ok");
    if !ok {
        return Err(err(StatusCode::UNAUTHORIZED, "Password salah."));
    }

    let user = SessionUser {
        id: row.get("id"),
        username: row.get("username"),
        role: row.get("role"),
    };
    let token = Uuid::new_v4().to_string();
    state.sessions.write().await.insert(token.clone(), user.clone());

    Ok(Json(LoginResponse { token, user }))
}

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<AuthPayload>,
) -> ApiResult<Response> {
    let username = payload.username.trim().to_string();
    if username.is_empty() || payload.password.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Username dan password wajib diisi."));
    }

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let exists = client
        .query_opt("SELECT id FROM users WHERE LOWER(username) = LOWER($1)", &[&username])
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query gagal: {e}")))?;

    if exists.is_some() {
        return Err(err(StatusCode::CONFLICT, "Username sudah terdaftar, pilih username lain."));
    }

    let row = client
        .query_one(
            "INSERT INTO users (username, password_hash, role) VALUES ($1, crypt($2, gen_salt('bf')), 'user') RETURNING id, username, role",
            &[&username, &payload.password],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal mendaftar: {e}")))?;

    let user = SessionUser {
        id: row.get("id"),
        username: row.get("username"),
        role: row.get("role"),
    };
    Ok((StatusCode::CREATED, Json(user)).into_response())
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Json<serde_json::Value> {
    if let Some(token) = extract_token(&headers) {
        state.sessions.write().await.remove(&token);
    }
    Json(serde_json::json!({ "ok": true }))
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<SessionUser>> {
    let user = require_user(&state, &headers).await?;
    Ok(Json(user))
}

#[derive(Deserialize)]
pub struct DashboardQuery {
    pub wallet: Option<String>,
    pub year: i32,
    pub month: i32,
}

#[derive(Clone, Default, Serialize)]
pub struct BucketPoint {
    pub masuk: i64,
    pub keluar: i64,
    pub pinjam: i64,
}

#[derive(Serialize)]
pub struct DashboardResponse {
    pub saldo_kumulatif: i64,
    pub month_in: i64,
    pub month_out: i64,
    pub month_loan: i64,
    pub year_in: i64,
    pub year_out: i64,
    pub year_loan: i64,
    pub annual: Vec<BucketPoint>,
    pub weekly: Vec<BucketPoint>,
    pub daily: Vec<BucketPoint>,
}

pub async fn get_dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DashboardQuery>,
) -> ApiResult<Json<DashboardResponse>> {
    let user = require_user(&state, &headers).await?;
    let wallet = Wallet::from_str(q.wallet.as_deref());
    let k_tbl = wallet.keuangan_table();
    let p_tbl = wallet.pinjam_table();
    let month = q.month.clamp(1, 12);
    let max_d = days_in_month(q.year, month);
    let end_date = format!("{:04}-{:02}-{:02}", q.year, month, max_d);

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let saldo_row = client
        .query_one(
            &format!(
                "SELECT COALESCE(SUM(uang_masuk) - SUM(uang_keluar), 0)::bigint AS saldo FROM {k_tbl} WHERE user_id = $1 AND tanggal <= $2::text::date"
            ),
            &[&user.id, &end_date],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query saldo gagal: {e}")))?;
    let saldo_kumulatif: i64 = saldo_row.get("saldo");

    let mut annual = vec![BucketPoint::default(); 12];
    let mut weekly = vec![BucketPoint::default(); 5];
    let mut daily = vec![BucketPoint::default(); max_d];

    let k_annual_rows = client
        .query(
            &format!(
                "SELECT EXTRACT(MONTH FROM tanggal)::int AS m, COALESCE(SUM(uang_masuk), 0)::bigint AS masuk, COALESCE(SUM(uang_keluar), 0)::bigint AS keluar FROM {k_tbl} WHERE user_id = $1 AND EXTRACT(YEAR FROM tanggal)::int = $2 GROUP BY 1"
            ),
            &[&user.id, &q.year],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query tahunan gagal: {e}")))?;

    let mut year_in = 0i64;
    let mut year_out = 0i64;
    for r in k_annual_rows {
        let m: i32 = r.get("m");
        let masuk: i64 = r.get("masuk");
        let keluar: i64 = r.get("keluar");
        year_in += masuk;
        year_out += keluar;
        if (1..=12).contains(&m) {
            annual[(m - 1) as usize].masuk = masuk;
            annual[(m - 1) as usize].keluar = keluar;
        }
    }

    let p_annual_rows = client
        .query(
            &format!(
                "SELECT EXTRACT(MONTH FROM tanggal)::int AS m, COALESCE(SUM(jumlah), 0)::bigint AS pinjam FROM {p_tbl} WHERE user_id = $1 AND EXTRACT(YEAR FROM tanggal)::int = $2 GROUP BY 1"
            ),
            &[&user.id, &q.year],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query pinjam tahunan gagal: {e}")))?;

    let mut year_loan = 0i64;
    for r in p_annual_rows {
        let m: i32 = r.get("m");
        let pinjam_val: i64 = r.get("pinjam");
        year_loan += pinjam_val;
        if (1..=12).contains(&m) {
            annual[(m - 1) as usize].pinjam = pinjam_val;
        }
    }

    let k_daily_rows = client
        .query(
            &format!(
                "SELECT EXTRACT(DAY FROM tanggal)::int AS d, COALESCE(SUM(uang_masuk), 0)::bigint AS masuk, COALESCE(SUM(uang_keluar), 0)::bigint AS keluar FROM {k_tbl} WHERE user_id = $1 AND EXTRACT(YEAR FROM tanggal)::int = $2 AND EXTRACT(MONTH FROM tanggal)::int = $3 GROUP BY 1"
            ),
            &[&user.id, &q.year, &month],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query harian gagal: {e}")))?;

    let mut month_in = 0i64;
    let mut month_out = 0i64;
    for r in k_daily_rows {
        let d: i32 = r.get("d");
        let masuk: i64 = r.get("masuk");
        let keluar: i64 = r.get("keluar");
        month_in += masuk;
        month_out += keluar;
        if d >= 1 && (d as usize) <= max_d {
            daily[(d - 1) as usize].masuk = masuk;
            daily[(d - 1) as usize].keluar = keluar;
            let w = (((d - 1) / 7) as usize).min(4);
            weekly[w].masuk += masuk;
            weekly[w].keluar += keluar;
        }
    }

    let p_daily_rows = client
        .query(
            &format!(
                "SELECT EXTRACT(DAY FROM tanggal)::int AS d, COALESCE(SUM(jumlah), 0)::bigint AS pinjam FROM {p_tbl} WHERE user_id = $1 AND EXTRACT(YEAR FROM tanggal)::int = $2 AND EXTRACT(MONTH FROM tanggal)::int = $3 GROUP BY 1"
            ),
            &[&user.id, &q.year, &month],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query pinjam harian gagal: {e}")))?;

    let mut month_loan = 0i64;
    for r in p_daily_rows {
        let d: i32 = r.get("d");
        let pinjam_val: i64 = r.get("pinjam");
        month_loan += pinjam_val;
        if d >= 1 && (d as usize) <= max_d {
            daily[(d - 1) as usize].pinjam = pinjam_val;
            let w = (((d - 1) / 7) as usize).min(4);
            weekly[w].pinjam += pinjam_val;
        }
    }

    Ok(Json(DashboardResponse {
        saldo_kumulatif,
        month_in,
        month_out,
        month_loan,
        year_in,
        year_out,
        year_loan,
        annual,
        weekly,
        daily,
    }))
}

#[derive(Deserialize)]
pub struct ListKeuanganQuery {
    pub wallet: Option<String>,
    pub year: i32,
    pub month: i32,
    pub kind: String,
    pub keyword: Option<String>,
}

#[derive(Serialize)]
pub struct KeuanganItem {
    pub id: i64,
    pub user_id: i64,
    pub tanggal: String,
    pub keterangan: String,
    pub uang_masuk: i64,
    pub uang_keluar: i64,
}

#[derive(Serialize)]
pub struct KeuanganListResponse {
    pub items: Vec<KeuanganItem>,
}

pub async fn list_keuangan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ListKeuanganQuery>,
) -> ApiResult<Json<KeuanganListResponse>> {
    let user = require_user(&state, &headers).await?;
    let wallet = Wallet::from_str(q.wallet.as_deref());
    let tbl = wallet.keuangan_table();
    let is_masuk = validate_keuangan_kind(&q.kind)?;
    let col_cond = if is_masuk { "uang_masuk > 0" } else { "uang_keluar > 0" };
    let kw = format!("%{}%", q.keyword.unwrap_or_default().trim());

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let rows = client
        .query(
            &format!(
                "SELECT id, user_id, tanggal::text AS tanggal, keterangan, uang_masuk, uang_keluar
                 FROM {tbl}
                 WHERE user_id = $1
                   AND EXTRACT(YEAR FROM tanggal)::int = $2
                   AND EXTRACT(MONTH FROM tanggal)::int = $3
                   AND {col_cond}
                   AND (keterangan ILIKE $4 OR tanggal::text ILIKE $4 OR uang_masuk::text ILIKE $4 OR uang_keluar::text ILIKE $4)
                 ORDER BY tanggal ASC, id ASC"
            ),
            &[&user.id, &q.year, &q.month, &kw],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query keuangan gagal: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| KeuanganItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            tanggal: r.get("tanggal"),
            keterangan: r.get("keterangan"),
            uang_masuk: r.get("uang_masuk"),
            uang_keluar: r.get("uang_keluar"),
        })
        .collect();

    Ok(Json(KeuanganListResponse { items }))
}

#[derive(Deserialize)]
pub struct SaveKeuanganPayload {
    pub wallet: Option<String>,
    pub kind: String,
    pub tanggal: String,
    pub keterangan: String,
    pub jumlah: i64,
}

pub async fn create_keuangan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(p): Json<SaveKeuanganPayload>,
) -> ApiResult<Response> {
    let user = require_user(&state, &headers).await?;
    validate_ymd(&p.tanggal)?;
    let ket = p.keterangan.trim().to_string();
    if ket.is_empty() || p.jumlah < 1 {
        return Err(err(StatusCode::BAD_REQUEST, "Keterangan wajib diisi dan nominal minimal 1."));
    }

    let tbl = Wallet::from_str(p.wallet.as_deref()).keuangan_table();
    let is_masuk = validate_keuangan_kind(&p.kind)?;
    let (masuk, keluar) = if is_masuk { (p.jumlah, 0) } else { (0, p.jumlah) };

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let row = client
        .query_one(
            &format!(
                "INSERT INTO {tbl} (user_id, tanggal, keterangan, uang_masuk, uang_keluar) VALUES ($1, $2::text::date, $3, $4, $5) RETURNING id"
            ),
            &[&user.id, &p.tanggal, &ket, &masuk, &keluar],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal menyimpan: {e}")))?;

    let id: i64 = row.get("id");
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))).into_response())
}

pub async fn update_keuangan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(p): Json<SaveKeuanganPayload>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = require_user(&state, &headers).await?;
    validate_ymd(&p.tanggal)?;
    let ket = p.keterangan.trim().to_string();
    if ket.is_empty() || p.jumlah < 1 {
        return Err(err(StatusCode::BAD_REQUEST, "Keterangan wajib diisi dan nominal minimal 1."));
    }

    let tbl = Wallet::from_str(p.wallet.as_deref()).keuangan_table();
    let is_masuk = validate_keuangan_kind(&p.kind)?;
    let (masuk, keluar) = if is_masuk { (p.jumlah, 0) } else { (0, p.jumlah) };

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let affected = client
        .execute(
            &format!(
                "UPDATE {tbl} SET tanggal = $1::text::date, keterangan = $2, uang_masuk = $3, uang_keluar = $4 WHERE id = $5 AND user_id = $6"
            ),
            &[&p.tanggal, &ket, &masuk, &keluar, &id, &user.id],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal memperbarui: {e}")))?;

    if affected == 0 {
        return Err(err(StatusCode::NOT_FOUND, "Data transaksi tidak ditemukan."));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct WalletQuery {
    pub wallet: Option<String>,
}

pub async fn delete_keuangan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<WalletQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = require_user(&state, &headers).await?;
    let tbl = Wallet::from_str(q.wallet.as_deref()).keuangan_table();

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let affected = client
        .execute(
            &format!("DELETE FROM {tbl} WHERE id = $1 AND user_id = $2"),
            &[&id, &user.id],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal menghapus: {e}")))?;

    if affected == 0 {
        return Err(err(StatusCode::NOT_FOUND, "Data transaksi tidak ditemukan."));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ListPinjamQuery {
    pub wallet: Option<String>,
    pub year: i32,
    pub month: i32,
    pub keyword: Option<String>,
}

#[derive(Serialize)]
pub struct PinjamItem {
    pub id: i64,
    pub user_id: i64,
    pub tanggal: String,
    pub keterangan: String,
    pub asal_pinjam: String,
    pub jumlah: i64,
}

#[derive(Serialize)]
pub struct PinjamListResponse {
    pub items: Vec<PinjamItem>,
}

pub async fn list_pinjam(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ListPinjamQuery>,
) -> ApiResult<Json<PinjamListResponse>> {
    let user = require_user(&state, &headers).await?;
    let tbl = Wallet::from_str(q.wallet.as_deref()).pinjam_table();
    let kw = format!("%{}%", q.keyword.unwrap_or_default().trim());

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let rows = client
        .query(
            &format!(
                "SELECT id, user_id, tanggal::text AS tanggal, COALESCE(keterangan, '') AS keterangan, COALESCE(asal_pinjam, 'Orang') AS asal_pinjam, COALESCE(jumlah, 0)::bigint AS jumlah
                 FROM {tbl}
                 WHERE user_id = $1
                   AND EXTRACT(YEAR FROM tanggal)::int = $2
                   AND EXTRACT(MONTH FROM tanggal)::int = $3
                   AND (COALESCE(keterangan, '') ILIKE $4 OR COALESCE(asal_pinjam, '') ILIKE $4 OR tanggal::text ILIKE $4 OR COALESCE(jumlah, 0)::text ILIKE $4)
                 ORDER BY tanggal ASC, id ASC"
            ),
            &[&user.id, &q.year, &q.month, &kw],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query pinjam gagal: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| PinjamItem {
            id: r.get("id"),
            user_id: r.get("user_id"),
            tanggal: r.get("tanggal"),
            keterangan: r.get("keterangan"),
            asal_pinjam: r.get("asal_pinjam"),
            jumlah: r.get("jumlah"),
        })
        .collect();

    Ok(Json(PinjamListResponse { items }))
}

#[derive(Deserialize)]
pub struct SavePinjamPayload {
    pub wallet: Option<String>,
    pub tanggal: String,
    pub keterangan: String,
    pub asal_pinjam: String,
    pub jumlah: i64,
}

pub async fn create_pinjam(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(p): Json<SavePinjamPayload>,
) -> ApiResult<Response> {
    let user = require_user(&state, &headers).await?;
    validate_ymd(&p.tanggal)?;
    validate_asal_pinjam(&p.asal_pinjam)?;
    let ket = p.keterangan.trim().to_string();
    if ket.is_empty() || p.jumlah < 1 {
        return Err(err(StatusCode::BAD_REQUEST, "Keterangan wajib diisi dan nominal minimal 1."));
    }

    let tbl = Wallet::from_str(p.wallet.as_deref()).pinjam_table();
    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let row = client
        .query_one(
            &format!(
                "INSERT INTO {tbl} (user_id, tanggal, keterangan, asal_pinjam, jumlah) VALUES ($1, $2::text::date, $3, $4, $5) RETURNING id"
            ),
            &[&user.id, &p.tanggal, &ket, &p.asal_pinjam, &p.jumlah],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal menyimpan pinjaman: {e}")))?;

    let id: i64 = row.get("id");
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))).into_response())
}

pub async fn update_pinjam(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(p): Json<SavePinjamPayload>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = require_user(&state, &headers).await?;
    validate_ymd(&p.tanggal)?;
    validate_asal_pinjam(&p.asal_pinjam)?;
    let ket = p.keterangan.trim().to_string();
    if ket.is_empty() || p.jumlah < 1 {
        return Err(err(StatusCode::BAD_REQUEST, "Keterangan wajib diisi dan nominal minimal 1."));
    }

    let tbl = Wallet::from_str(p.wallet.as_deref()).pinjam_table();
    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let affected = client
        .execute(
            &format!(
                "UPDATE {tbl} SET tanggal = $1::text::date, keterangan = $2, asal_pinjam = $3, jumlah = $4 WHERE id = $5 AND user_id = $6"
            ),
            &[&p.tanggal, &ket, &p.asal_pinjam, &p.jumlah, &id, &user.id],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal memperbarui pinjaman: {e}")))?;

    if affected == 0 {
        return Err(err(StatusCode::NOT_FOUND, "Data pinjaman tidak ditemukan."));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn delete_pinjam(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<WalletQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = require_user(&state, &headers).await?;
    let tbl = Wallet::from_str(q.wallet.as_deref()).pinjam_table();

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let affected = client
        .execute(
            &format!("DELETE FROM {tbl} WHERE id = $1 AND user_id = $2"),
            &[&id, &user.id],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal menghapus pinjaman: {e}")))?;

    if affected == 0 {
        return Err(err(StatusCode::NOT_FOUND, "Data pinjaman tidak ditemukan."));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct RiwayatQuery {
    pub wallet: Option<String>,
    pub start: String,
    pub end: String,
    pub keyword: Option<String>,
}

#[derive(Serialize)]
pub struct RiwayatResponse {
    pub items: Vec<KeuanganItem>,
    pub total_in: i64,
    pub total_out: i64,
    pub sisa_kumulatif: i64,
}

pub async fn list_riwayat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<RiwayatQuery>,
) -> ApiResult<Json<RiwayatResponse>> {
    let user = require_user(&state, &headers).await?;
    let start_ymd = validate_ymd(&q.start)?;
    let end_ymd = validate_ymd(&q.end)?;
    if start_ymd > end_ymd {
        return Err(err(StatusCode::BAD_REQUEST, "Tanggal awal tidak boleh lebih besar dari tanggal akhir."));
    }
    let tbl = Wallet::from_str(q.wallet.as_deref()).keuangan_table();
    let kw = format!("%{}%", q.keyword.unwrap_or_default().trim());

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let rows = client
        .query(
            &format!(
                "SELECT id, user_id, tanggal::text AS tanggal, keterangan, uang_masuk, uang_keluar
                 FROM {tbl}
                 WHERE user_id = $1
                   AND tanggal BETWEEN $2::text::date AND $3::text::date
                   AND (keterangan ILIKE $4 OR tanggal::text ILIKE $4 OR uang_masuk::text ILIKE $4 OR uang_keluar::text ILIKE $4)
                 ORDER BY tanggal ASC, id ASC"
            ),
            &[&user.id, &q.start, &q.end, &kw],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query riwayat gagal: {e}")))?;

    let mut total_in = 0i64;
    let mut total_out = 0i64;
    let items: Vec<KeuanganItem> = rows
        .into_iter()
        .map(|r| {
            let masuk: i64 = r.get("uang_masuk");
            let keluar: i64 = r.get("uang_keluar");
            total_in += masuk;
            total_out += keluar;
            KeuanganItem {
                id: r.get("id"),
                user_id: r.get("user_id"),
                tanggal: r.get("tanggal"),
                keterangan: r.get("keterangan"),
                uang_masuk: masuk,
                uang_keluar: keluar,
            }
        })
        .collect();

    let sisa_row = client
        .query_one(
            &format!(
                "SELECT COALESCE(SUM(uang_masuk) - SUM(uang_keluar), 0)::bigint AS sisa FROM {tbl} WHERE user_id = $1 AND tanggal <= $2::text::date"
            ),
            &[&user.id, &q.end],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query sisa gagal: {e}")))?;

    Ok(Json(RiwayatResponse {
        items,
        total_in,
        total_out,
        sisa_kumulatif: sisa_row.get("sisa"),
    }))
}

#[derive(Serialize)]
pub struct UsersListResponse {
    pub items: Vec<SessionUser>,
}

pub async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<UsersListResponse>> {
    require_admin(&state, &headers).await?;
    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let rows = client
        .query("SELECT id, username, role FROM users ORDER BY id ASC", &[])
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query users gagal: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| SessionUser {
            id: r.get("id"),
            username: r.get("username"),
            role: r.get("role"),
        })
        .collect();

    Ok(Json(UsersListResponse { items }))
}

#[derive(Deserialize)]
pub struct CreateUserPayload {
    pub username: String,
    pub password: String,
    pub role: String,
}

pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(p): Json<CreateUserPayload>,
) -> ApiResult<Response> {
    require_admin(&state, &headers).await?;
    let username = p.username.trim().to_string();
    let role = if p.role.eq_ignore_ascii_case("admin") { "admin" } else { "user" };
    if username.is_empty() || p.password.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Username dan password wajib diisi."));
    }

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let dup = client
        .query_opt("SELECT id FROM users WHERE LOWER(username) = LOWER($1)", &[&username])
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query gagal: {e}")))?;
    if dup.is_some() {
        return Err(err(StatusCode::CONFLICT, "Username sudah dipakai."));
    }

    let row = client
        .query_one(
            "INSERT INTO users (username, password_hash, role) VALUES ($1, crypt($2, gen_salt('bf')), $3) RETURNING id",
            &[&username, &p.password, &role],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal menambah pengguna: {e}")))?;

    let id: i64 = row.get("id");
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))).into_response())
}

#[derive(Deserialize)]
pub struct UpdateUserPayload {
    pub username: String,
    pub password: Option<String>,
    pub role: String,
}

pub async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(p): Json<UpdateUserPayload>,
) -> ApiResult<Json<serde_json::Value>> {
    let admin = require_admin(&state, &headers).await?;
    let username = p.username.trim().to_string();
    let role = if p.role.eq_ignore_ascii_case("admin") { "admin" } else { "user" };
    if username.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "Username wajib diisi."));
    }
    if admin.id == id && role != "admin" {
        return Err(err(StatusCode::BAD_REQUEST, "Admin tidak dapat menurunkan perannya sendiri."));
    }

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let dup = client
        .query_opt(
            "SELECT id FROM users WHERE LOWER(username) = LOWER($1) AND id <> $2",
            &[&username, &id],
        )
        .await
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Query gagal: {e}")))?;
    if dup.is_some() {
        return Err(err(StatusCode::CONFLICT, "Username sudah dipakai."));
    }

    let new_pw = p.password.unwrap_or_default();
    let affected = if new_pw.is_empty() {
        client
            .execute(
                "UPDATE users SET username = $1, role = $2, updated_at = NOW() WHERE id = $3",
                &[&username, &role, &id],
            )
            .await
    } else {
        client
            .execute(
                "UPDATE users SET username = $1, password_hash = crypt($2, gen_salt('bf')), role = $3, updated_at = NOW() WHERE id = $4",
                &[&username, &new_pw, &role, &id],
            )
            .await
    }
    .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, format!("Gagal memperbarui pengguna: {e}")))?;

    if affected == 0 {
        return Err(err(StatusCode::NOT_FOUND, "Pengguna tidak ditemukan."));
    }

    let caller_token = extract_token(&headers);
    let mut sessions = state.sessions.write().await;
    if !new_pw.is_empty() {
        sessions.retain(|tok, s| s.id != id || caller_token.as_deref() == Some(tok.as_str()));
    }
    for session in sessions.values_mut() {
        if session.id == id {
            session.username = username.clone();
            session.role = role.to_string();
        }
    }

    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn delete_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let admin = require_admin(&state, &headers).await?;
    if admin.id == id {
        return Err(err(StatusCode::BAD_REQUEST, "Akun yang sedang dipakai tidak bisa dihapus."));
    }

    let client = state.get_client().await.map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    match client.execute("DELETE FROM users WHERE id = $1", &[&id]).await {
        Ok(0) => Err(err(StatusCode::NOT_FOUND, "Pengguna tidak ditemukan.")),
        Ok(_) => {
            state.sessions.write().await.retain(|_, s| s.id != id);
            Ok(Json(serde_json::json!({ "ok": true })))
        }
        Err(_) => Err(err(
            StatusCode::CONFLICT,
            "Pengguna masih memiliki riwayat transaksi di database sehingga tidak dapat dihapus.",
        )),
    }
}
