# PROJECT_MAP.md — Peta Arsitektur & Indeks File `moneynotes-rust`

> Referensi cepat bagi AI dan developer untuk langsung menemukan file, simbol, baris kode, endpoint API, dan tabel PostgreSQL tanpa membaca ulang seluruh repositori.

---

## 1. Struktur Folder

```text
moneynotes-rust/
├── .env.example                # Template konfigurasi environment (aman untuk Git)
├── .gitignore                  # Abaikan .env, target/, dan moneynotes/dist/
├── AGENTS.md                   # Instruksi otomatis AI (dibaca pertama kali)
├── PROJECT_MAP.md              # Peta detail file, baris, API, & skema DB (file ini)
├── README.md                   # Dokumentasi umum & cara menjalankan
├── api/                        # Backend Rust (crate: moneynotes-api)
│   ├── Cargo.toml
│   ├── Cargo.lock
│   └── src/
│       ├── main.rs             # (107 baris) Loader .env, router Axum, wiring state, ServeDir dist/
│       ├── db.rs               # (93 baris) AppState, SessionUser, Wallet, koneksi PostgreSQL
│       └── handlers.rs         # (972 baris) Semua handler REST API & helper validasi/tanggal
└── moneynotes/                 # Frontend Rust WASM (crate: moneynotes, Leptos 0.7 CSR)
    ├── Cargo.toml
    ├── Cargo.lock
    ├── index.html              # (17 baris) Entry HTML Trunk + font Inter
    ├── style.css               # (1275 baris) CSS Dark Blue Glassmorphism, dashboard, chart, print
    └── src/
        ├── main.rs             # (388 baris) Entry WASM, Auth UI (Login/Sign Up), CircuitBackground
        ├── api.rs              # (94 baris) HTTP client gloo-net + Bearer token localStorage
        ├── models.rs           # (252 baris) Enum, struct DTO, konstanta bulan, formatter Rupiah
        ├── charts.rs           # (509 baris) 3 komponen SVG Smooth Area Chart
        └── dashboard.rs        # (1525 baris) Shell aplikasi & seluruh tampilan tab menu
```

> Repositori ini hanya menyimpan kode Rust murni (`api/` dan `moneynotes/`) beserta dokumentasi & peta AI (`README.md`, `AGENTS.md`, `PROJECT_MAP.md`).

---

## 2. Backend (`api/` — Crate `moneynotes-api`)

**Dependensi (`Cargo.toml`)**: `axum 0.8`, `serde 1` (`derive`), `serde_json 1`, `tokio 1` (`rt-multi-thread`, `macros`, `net`, `sync`), `tokio-postgres 0.7`, `tower-http 0.6` (`fs`), `uuid 1` (`v4`).

### `api/src/main.rs` (107 baris)
- Membaca file `.env` (dari `.` atau `../.env`) sebagai fallback bila environment variable belum diset (`load_dotenv()`, `get_env()`).
- Membaca konfigurasi: `DATABASE_URL` (wajib), `PORT` (default `3030`), `STATIC_DIR` (default `"../moneynotes/dist"`).
- Inisialisasi `AppState`, melakukan pengecekan awal koneksi PostgreSQL (gagal awal hanya warning, retry per request).
- Mendaftarkan route `/api/*` (lihat bagian 4) dan fallback static file SPA `ServeDir::new(&static_dir).fallback(ServeFile::new("{static_dir}/index.html"))`.

### `api/src/db.rs` (93 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L7–L11 | `struct AppState` | `database_url`, `db_client: Arc<RwLock<Option<Arc<Client>>>>`, `sessions: Arc<RwLock<HashMap<String, SessionUser>>>` |
| L14–L18 | `struct SessionUser` | `id: i64`, `username: String`, `role: String` |
| L21–L51 | `enum Wallet` | `Utama` \| `Bri` \| `Dana`; mapping tabel `keuangan_table()` (`keuangan`, `keuangan_bri`, `keuangan_dana`) dan `pinjam_table()` (`pinjam`, `pinjam_bri`, `pinjam_dana`) |
| L53–L93 | `impl AppState` | `new()`, `get_client()` (lazy singleton + reconnect otomatis jika `client.is_closed()`, `NoTls`) |

### `api/src/handlers.rs` (972 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L14–L20 | `ErrorBody`, `err()` | Format JSON error `{"error": "..."}` |
| L22–L42 | `extract_token()`, `require_user()`, `require_admin()` | Ambil Bearer token dari header `Authorization`, cek `state.sessions`, cek `role == "admin"` |
| L44–L79 | `jakarta_ymd()`, `ServerNowResponse`, `server_now()` | Konversi Unix epoch +7 jam (`Asia/Jakarta`) → `{year, month, day, timezone}` |
| L81–L108 | `days_in_month()`, `validate_ymd()` | Validasi format tanggal `YYYY-MM-DD` termasuk tahun kabisat, mengembalikan `(y, m, d)` |
| L110–L118 | `validate_keuangan_kind()` | Validasi ketat `kind` hanya `"masuk"` atau `"keluar"` |
| L120–L136 | `validate_asal_pinjam()` | Whitelist 7 nilai: `Orang`, `Bank Jago`, `Bank BCA`, `Bank SeaBank`, `Bank BRI`, `DANA`, `GoPay` |
| L138–L182 | `AuthPayload`, `LoginResponse`, `login()` | Verifikasi bcrypt `crypt($2, password_hash)` dengan `LOWER(username) = LOWER($1)`, buat token UUID v4 |
| L184–L217 | `register()` | Cek duplikat `LOWER(username)`, insert `role = 'user'` dengan `crypt($2, gen_salt('bf'))` |
| L219–L230 | `logout()`, `me()` | Hapus token dari `sessions` / kembalikan `SessionUser` aktif |
| L232–L395 | `DashboardQuery`, `BucketPoint`, `DashboardResponse`, `get_dashboard()` | Hitung `saldo_kumulatif`, total bulan & tahun, serta array `annual[12]`, `weekly[5]`, `daily[max_d]` |
| L397–L464 | `ListKeuanganQuery`, `KeuanganItem`, `KeuanganListResponse`, `list_keuangan()` | Filter `user_id`, tahun, bulan, `kind` (`masuk`/`keluar`), pencarian `ILIKE` |
| L466–L503 | `SaveKeuanganPayload`, `create_keuangan()` | Validasi tanggal, `kind`, keterangan tidak kosong, nominal >= 1, INSERT |
| L505–L538 | `update_keuangan()` | Validasi & UPDATE berdasarkan `id` dan `user_id` |
| L540–L567 | `WalletQuery`, `delete_keuangan()` | DELETE berdasarkan `id` dan `user_id` |
| L569–L631 | `ListPinjamQuery`, `PinjamItem`, `PinjamListResponse`, `list_pinjam()` | Filter `user_id`, tahun, bulan, pencarian `ILIKE` |
| L633–L668 | `SavePinjamPayload`, `create_pinjam()` | Validasi tanggal, `asal_pinjam`, keterangan, nominal >= 1, INSERT |
| L670–L700 | `update_pinjam()` | UPDATE pinjaman berdasarkan `id` dan `user_id` |
| L702–L725 | `delete_pinjam()` | DELETE pinjaman berdasarkan `id` dan `user_id` |
| L727–L809 | `RiwayatQuery`, `RiwayatResponse`, `list_riwayat()` | Transaksi rentang `start`..`end` (validasi `start <= end`) + `total_in`, `total_out`, `sisa_kumulatif` s.d `end` |
| L811–L837 | `UsersListResponse`, `list_users()` | Admin-only: daftar semua user diurutkan `id ASC` |
| L839–L877 | `CreateUserPayload`, `create_user()` | Admin-only: tambah user baru dengan hash bcrypt |
| L879–L948 | `UpdateUserPayload`, `update_user()` | Admin-only: anti self-demote, ubah username/role & opsional password, sinkronkan/revoke entry di `state.sessions` |
| L950–L972 | `delete_user()` | Admin-only: tolak hapus diri sendiri, hapus sesi user terkait, return 409 jika masih ada FK transaksi |

---

## 3. Frontend (`moneynotes/` — Crate `moneynotes`)

**Dependensi (`Cargo.toml`)**: `gloo-net 0.6`, `js-sys 0.3`, `leptos 0.7` (`csr`), `serde 1` (`derive`), `serde_json 1`, `web-sys 0.3` (`Storage`, `Window`).

### `moneynotes/index.html` (17 baris)
- `<title>`: `MoneyNotes — Dashboard Keuangan (Rust)`.
- Google Fonts `Inter`, Trunk CSS (`style.css`), Trunk Rust WASM.

### `moneynotes/src/api.rs` (94 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L5 | `TOKEN_KEY` | `"mn_token"` di `localStorage` |
| L11–L26 | `get_token()`, `set_token()`, `clear_token()` | Manajemen token Bearer di `window.localStorage` |
| L28–L39 | `url_encode()` | Percent-encoding untuk query string & data URL CSV |
| L41–L76 | `send_request<T>()` | Wrapper `gloo_net::http::RequestBuilder` dengan header `Authorization: Bearer` & parse error JSON |
| L78–L94 | `api_get()`, `api_post()`, `api_put()`, `api_delete()` | Helper publik REST call |

### `moneynotes/src/models.rs` (252 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L4–L25 | `enum MenuTab` | `Dashboard`, `UangMasuk`, `UangKeluar`, `UangPinjam`, `Riwayat`, `Users` |
| L27–L60 | `enum Wallet` | `Utama` (`"utama"` / `"Utama (BCA)"`), `Bri` (`"bri"` / `"BRI"`), `Dana` (`"dana"` / `"DANA"`) |
| L62–L102 | `enum AsalPinjam` | 7 sumber pinjaman (harus sama dengan `validate_asal_pinjam` di backend) |
| L104–L170 | Struct DTO | `SessionUser` (+ `is_admin()`), `BucketPoint` (+ `max_val()`), `DashboardResponse`, `KeuanganItem`, `PinjamItem`, `RiwayatResponse` |
| L172–L188 | `MONTH_NAMES`, `MONTH_SHORT` | Nama bulan penuh & singkat Bahasa Indonesia |
| L190–L252 | Helper | `current_today_ymd()`, `month_name()`, `days_in_month()`, `format_rp()`, `format_compact_rp()` |

### `moneynotes/src/main.rs` (388 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L16–L31 | `AuthReq`, `LoginResp`, `LogoutResp` | Payload/response lokal auth |
| L33–L35 | `main()` | `leptos::mount::mount_to_body(App)` |
| L38–L327 | `App` | Cek sesi awal via `/api/me`, `Memo` `is_logged_in` (cegah remount saat profil berubah), switch Login ↔ Sign Up dengan animasi sliding + toast, render `MoneyNotesApp` jika login |
| L329–L388 | `UserIcon`, `LockIcon`, `CircuitBackground` | Ikon input SVG & background garis sirkuit bercahaya |

### `moneynotes/src/charts.rs` (509 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L6–L23 | `chart_legend()` | Legend Masuk (hijau), Keluar (merah), Pinjam (amber) |
| L25–L68 | `build_spline_paths()` | Generator path SVG cubic bezier + area fill |
| L75–L299 | `render_spline_svg()` | Renderer SVG reusable (`viewBox="0 0 960 258"`) dengan grid, gradien, hover readout, guide line, dan marker titik |
| L301–L365 | `AnnualChart` | Grafik 12 bulan dengan highlight bulan terpilih |
| L367–L444 | `WeeklyChart` | Grafik 5 minggu (`M1`–`M5`: 1-7, 8-14, 15-21, 22-28, 29-akhir) |
| L446–L509 | `DailyChart` | Grafik per tanggal sesuai jumlah hari di bulan terpilih |

### `moneynotes/src/dashboard.rs` (1525 baris)
| Baris | Simbol | Deskripsi |
|---|---|---|
| L13–L76 | Struct lokal | `KeuanganListResp`, `PinjamListResp`, `UsersListResp`, `ServerNowResp`, `OkResp`, `IdResp`, `SaveKeuanganReq`, `SavePinjamReq`, `CreateUserReq`, `UpdateUserReq` |
| L78–L85 | `csv_escape()` | Escaping field CSV |
| L87–L349 | `MoneyNotesApp` | Shell utama: sidebar navigasi, info user + logout, topbar pemilih Dompet/Bulan/Tahun, sinkronisasi waktu server `/api/now`, routing tab `MenuTab`, toast notice |
| L351–L447 | `DashboardView` | Fetch `/api/dashboard`, 4 KPI card (Saldo Kumulatif, Uang Masuk, Uang Keluar, Uang Pinjam), render 3 komponen grafik |
| L449–L728 | `KeuanganPageView` | Reusable untuk `UangMasuk` (`is_masuk=true`) & `UangKeluar` (`is_masuk=false`): strip KPI, form tambah/edit, pencarian, tabel + hapus |
| L730–L1012 | `PinjamPageView` | CRUD `Uang Pinjam` dengan dropdown `AsalPinjam`, strip KPI, pencarian, tabel |
| L1014–L1223 | `RiwayatView` | Filter rentang tanggal (`Dari`–`s.d`), pencarian, **Ekspor Excel (.csv)** via data URL UTF-8 BOM, **Cetak / PDF** (`window.print()`), ringkasan & tabel |
| L1225–L1462 | `UsersView` | Khusus admin: statistik akun, form tambah/edit user (password opsional saat edit), tabel & hapus (anti self-delete) |
| L1464–L1520 | `WalletIcon`, `TabIcon` | Ikon SVG sidebar & logo |

### `moneynotes/style.css` (1275 baris)
| Baris | Bagian |
|---|---|
| L32–L70 | Background `.page-wrapper`, `.circuit-bg`, animasi `.node-pulse` |
| L71–L164 | Kartu glassmorphism `.auth-card` & transisi sliding panel Login/Sign Up |
| L165–L357 | Input box glow, `.submit-btn` ripple/shine, footer & switch link |
| L358–L445 | `.overlay-container` yang bergeser antara `HELLO, FRIEND!` dan `MONEY NOTES` |
| L446–L475 | `.toast-banner` notifikasi |
| L476–L807 | Layout dashboard (`.mn-shell`, `.mn-sidebar`, `.mn-topbar`, `.kpi-grid`, `.kpi-card`) |
| L808–L892 | Styling grafik (`.chart-card`, `.chart-legend`, `.chart-readout`, `.svg-scroll`) |
| L893–L1096 | Form transaksi, toolbar riwayat, tabel `.tx-table`, tombol aksi, badge |
| L1097–L1194 | `@media (max-width: 960px)` responsif mobile/tablet |
| L1195–L1275 | `@media print` tampilan cetak / PDF (`.no-print`, `.print-only-header`) |

---

## 4. Kontrak REST API

| Method | Path | Auth | Query / Body | Response | Handler (`handlers.rs`) | Caller Frontend |
|---|---|---|---|---|---|---|
| `GET` | `/api/health` | Publik | — | `{"status":"ok"}` | `main.rs` L29 | — |
| `GET` | `/api/now` | Publik | — | `{year, month, day, timezone}` | `server_now` L71 | `dashboard.rs` L103 |
| `POST` | `/api/login` | Publik | `{username, password}` | `{token, user}` | `login` L149 | `main.rs` L141 |
| `POST` | `/api/register` | Publik | `{username, password}` | `201 SessionUser` | `register` L184 | `main.rs` L107 |
| `POST` | `/api/logout` | Token (opsional) | `{}` | `{"ok":true}` | `logout` L219 | `main.rs` L154 |
| `GET` | `/api/me` | User | — | `SessionUser` | `me` L226 | `main.rs` L60 |
| `GET` | `/api/dashboard` | User | `?wallet&year&month` | `DashboardResponse` | `get_dashboard` L259 | `dashboard.rs` L368 |
| `GET` | `/api/keuangan` | User | `?wallet&year&month&kind&keyword` | `{items: KeuanganItem[]}` | `list_keuangan` L420 | `dashboard.rs` L491 |
| `POST` | `/api/keuangan` | User | `SaveKeuanganPayload` | `201 {"id"}` | `create_keuangan` L474 | `dashboard.rs` L546 |
| `PUT` | `/api/keuangan/{id}` | User | `SaveKeuanganPayload` | `{"ok":true}` | `update_keuangan` L505 | `dashboard.rs` L542 |
| `DELETE` | `/api/keuangan/{id}` | User | `?wallet` | `{"ok":true}` | `delete_keuangan` L544 | `dashboard.rs` L700 |
| `GET` | `/api/pinjam` | User | `?wallet&year&month&keyword` | `{items: PinjamItem[]}` | `list_pinjam` L591 | `dashboard.rs` L770 |
| `POST` | `/api/pinjam` | User | `SavePinjamPayload` | `201 {"id"}` | `create_pinjam` L641 | `dashboard.rs` L823 |
| `PUT` | `/api/pinjam/{id}` | User | `SavePinjamPayload` | `{"ok":true}` | `update_pinjam` L670 | `dashboard.rs` L819 |
| `DELETE` | `/api/pinjam/{id}` | User | `?wallet` | `{"ok":true}` | `delete_pinjam` L702 | `dashboard.rs` L984 |
| `GET` | `/api/riwayat` | User | `?wallet&start&end&keyword` | `RiwayatResponse` | `list_riwayat` L742 | `dashboard.rs` L1047 |
| `GET` | `/api/users` | Admin | — | `{items: SessionUser[]}` | `list_users` L815 | `dashboard.rs` L1245 |
| `POST` | `/api/users` | Admin | `CreateUserPayload` | `201 {"id"}` | `create_user` L845 | `dashboard.rs` L1310 |
| `PUT` | `/api/users/{id}` | Admin | `UpdateUserPayload` | `{"ok":true}` | `update_user` L885 | `dashboard.rs` L1292 |
| `DELETE` | `/api/users/{id}` | Admin | — | `{"ok":true}` | `delete_user` L950 | `dashboard.rs` L1440 |

---

## 5. Tabel PostgreSQL (dari query di `handlers.rs` & `db.rs`)

> Tidak ada file migrasi `.sql` di dalam repo.

| Tabel | Kolom yang Direferensikan |
|---|---|
| `users` | `id`, `username`, `password_hash` (bcrypt via `pgcrypto`), `role` (`'admin'`/`'user'`), `updated_at` |
| `keuangan`, `keuangan_bri`, `keuangan_dana` | `id`, `user_id`, `tanggal` (`date`), `keterangan`, `uang_masuk`, `uang_keluar` |
| `pinjam`, `pinjam_bri`, `pinjam_dana` | `id`, `user_id`, `tanggal` (`date`), `keterangan`, `asal_pinjam`, `jumlah` |

---

## 6. Checklist Modifikasi Umum

- **Menambah Dompet (`Wallet`) baru**:
  1. `api/src/db.rs`: tambah variant di `Wallet`, `from_str`, `keuangan_table`, `pinjam_table`.
  2. `moneynotes/src/models.rs`: tambah variant di `Wallet`, `ALL`, `code`, `label`, `from_code`.
  3. Pastikan tabel `keuangan_<kode>` dan `pinjam_<kode>` sudah ada di PostgreSQL.
- **Menambah `AsalPinjam` baru**:
  1. `api/src/handlers.rs` (`validate_asal_pinjam`, L120–L136): tambah string ke array `ALLOWED`.
  2. `moneynotes/src/models.rs` (`AsalPinjam`, L62–L102): tambah variant, `ALL`, dan `label()`.
- **Menambah halaman/tab menu baru**:
  1. `moneynotes/src/models.rs`: tambah variant di `MenuTab` & `label()`.
  2. `moneynotes/src/dashboard.rs`: tambah di `main_tabs`, match `active_tab`, buat komponen view, dan tambah ikon di `TabIcon`.
  3. Jika butuh endpoint baru: tambahkan di `api/src/handlers.rs` dan daftarkan di `api/src/main.rs`.
- **Build & Jalankan Lokal**:
  - Frontend WASM: `cd moneynotes && trunk build --release` (menghasilkan `dist/`).
  - Backend API + serve static: set `DATABASE_URL` dan `STATIC_DIR` (mengarah ke `moneynotes/dist`), lalu `cd api && cargo run --release`.
