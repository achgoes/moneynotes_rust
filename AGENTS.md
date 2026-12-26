# AGENTS.md — Panduan Awal AI untuk `moneynotes-rust`

> **WAJIB DIBACA PERTAMA:** File ini dimuat otomatis saat AI mulai bekerja di repositori ini.
> Jangan scan ulang seluruh folder atau membaca file besar secara penuh sebelum mengecek peta di bawah.

## Ringkasan Proyek

**MoneyNotes V2** adalah aplikasi web pencatatan keuangan pribadi full-stack **Rust**:
- **Backend** (`api/`): Crate `moneynotes-api` (`axum 0.8` + `tokio-postgres 0.7` + `tower-http 0.6`), melayani REST API `/api/*` dan static files `dist/` di port `3030`.
- **Frontend** (`moneynotes/`): Crate `moneynotes` (`leptos 0.7` CSR/WASM + `gloo-net 0.6` + `trunk`), tema *Dark Blue Glassmorphism* + grafik SVG *Smooth Area Chart*.
- **Database**: PostgreSQL eksternal (via env `DATABASE_URL`), autentikasi hash bcrypt menggunakan ekstensi `pgcrypto`.
- **Toolchain**: Rust (`cargo` / `rustc`) + target `wasm32-unknown-unknown` + `trunk` (tidak terpasang secara native di host Windows ini).

## Peta Lengkap

Untuk detail isi setiap file, nomor baris fungsi/struct/komponen, kontrak REST API, dan skema tabel PostgreSQL, **buka [PROJECT_MAP.md](./PROJECT_MAP.md)** lalu langsung baca rentang baris spesifik yang dibutuhkan.

## Routing Cepat (Ingin Ubah Apa → Buka File Mana)

| Kebutuhan Modifikasi | File Target | Catatan Penting |
|---|---|---|
| Tambah/ubah route API atau static serving | `api/src/main.rs` | 107 baris (termasuk loader `.env`); `STATIC_DIR` default `"../moneynotes/dist"` |
| Koneksi DB, `AppState`, `SessionUser`, `Wallet` | `api/src/db.rs` | Ubah `Wallet` juga di `moneynotes/src/models.rs` |
| Endpoint login/register/logout/me | `api/src/handlers.rs` (L138–L230) | Session disimpan di memori (`RwLock<HashMap>`) |
| Endpoint dashboard & agregasi grafik | `api/src/handlers.rs` (L232–L395) | Return `saldo_kumulatif`, `annual`, `weekly`, `daily` |
| CRUD Uang Masuk / Uang Keluar | `api/src/handlers.rs` (L397–L567) | Tabel dinamis dari `Wallet::keuangan_table()`; `kind` tervalidasi |
| CRUD Uang Pinjam & validasi `asal_pinjam` | `api/src/handlers.rs` (L120–L136, L569–L725) | Ubah `AsalPinjam` juga di `moneynotes/src/models.rs` |
| Endpoint Riwayat (rentang tanggal & total) | `api/src/handlers.rs` (L727–L809) | Validasi `start <= end` |
| CRUD Pengguna (admin-only) | `api/src/handlers.rs` (L811–L972) | Anti self-delete, anti self-demote, revoke session saat ganti password |
| Helper HTTP client & Bearer token (`localStorage`) | `moneynotes/src/api.rs` | Key token: `"mn_token"` |
| Enum `MenuTab`, `Wallet`, `AsalPinjam`, DTO, formatter Rp | `moneynotes/src/models.rs` | Harus sinkron dengan backend |
| Halaman Login, Sign Up, cek sesi, background SVG | `moneynotes/src/main.rs` | |
| 3 Grafik SVG (`AnnualChart`, `WeeklyChart`, `DailyChart`) | `moneynotes/src/charts.rs` | Spline cubic bezier |
| Shell sidebar/topbar & semua tab UI (`Dashboard`, `Masuk`, `Keluar`, `Pinjam`, `Riwayat`, `Users`) | `moneynotes/src/dashboard.rs` | File besar (1525 baris); cek rentang baris di `PROJECT_MAP.md` |
| Styling CSS, responsif `@media`, cetak `@media print` | `moneynotes/style.css` | File besar (1275 baris); cek bagian di `PROJECT_MAP.md` |

## Invarian Penting

1. **Sinkronisasi Backend ↔ Frontend**: Perubahan nama field JSON, daftar `Wallet`, atau daftar `AsalPinjam` wajib diterapkan di kedua crate (`api` dan `moneynotes`).
2. **Keamanan & Session**: Semua query data transaksi wajib difilter `WHERE user_id = $1` dan memakai parameter query (`$1`, `$2`, ...). Menu `/api/users*` wajib melalui `require_admin`.
3. **Timezone**: Waktu default server memakai UTC+7 (`Asia/Jakarta`) via `GET /api/now` (`jakarta_ymd()` di `handlers.rs`).
4. **Build Frontend WASM**: Setelah mengubah file di `moneynotes/`, rebuild dengan `trunk build --release` agar `dist/` terbarui.
5. **Jaga Peta Tetap Akurat**: Jika menambah/menghapus file, endpoint API, tabel DB, atau mengubah struktur besar, perbarui `PROJECT_MAP.md` (dan tabel routing di `AGENTS.md` jika perlu).
