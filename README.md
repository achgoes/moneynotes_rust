# MoneyNotes V2 (Rust Code)

Aplikasi web pencatatan keuangan pribadi (**MoneyNotes V2**) yang dibangun sepenuhnya menggunakan **Rust**:
- **Frontend**: [Leptos 0.7 (CSR / WebAssembly)](./moneynotes) + CSS *Dark Blue Glassmorphism* + SVG **Smooth Area Chart**
- **Backend**: [Axum + tokio-postgres + Tower HTTP](./api) (melayani REST API `/api/...` sekaligus static assets hasil build `dist/`)

---

## Fitur Utama

1. **Autentikasi & Hak Akses (RBAC)**:
   - Login, Sign Up (`role: user`), Logout, dan sesi token Bearer (`localStorage`).
   - Manajemen **Pengguna** khusus role `admin` (tambah, edit, hapus dengan proteksi anti *self-delete*).
2. **Multi-Dompet / Rekening**:
   - Mendukung pilihan dompet `Utama (BCA)`, `BRI`, dan `DANA` yang terhubung ke tabel masing-masing di PostgreSQL.
3. **Dashboard Real-Time (Otomatis Bulan Server `Asia/Jakarta`)**:
   - Ringkasan **Saldo Terakhir (Kumulatif)**, **Uang Masuk**, **Uang Keluar**, dan **Uang Pinjam**.
   - 3 **Smooth Area Chart** interaktif: **Grafik Tahunan** (12 bulan), **Grafik Mingguan** (`M1–M5`), dan **Grafik Harian**.
4. **Manajemen Transaksi & Pinjaman**:
   - **Uang Masuk** & **Uang Keluar**: tambah, edit, hapus, cari real-time, dan total otomatis (tanggal default otomatis hari ini).
   - **Uang Pinjam**: pencatatan pinjaman dengan 7 pilihan sumber (`Orang`, `Bank Jago`, `Bank BCA`, `Bank SeaBank`, `Bank BRI`, `DANA`, `GoPay`).
5. **Riwayat & Ekspor Laporan**:
   - Filter rentang tanggal (`Dari` – `s.d`), pencarian, **Ekspor Excel (.csv)**, dan **Cetak / PDF**.

---

## Skema Alur Web Apps

```mermaid
flowchart LR
    U["Browser (Leptos WASM)"] -->|"Login / Register / Bearer Token"| API["Rust Axum API (:3030)"]
    U -->|"GET /api/now, /api/dashboard"| API
    U -->|"CRUD /api/keuangan, /api/pinjam, /api/users"| API
    U -->|"GET /api/riwayat, Ekspor CSV / Cetak PDF"| API
    API -->|"Serve Static dist/"| U
    API -->|"tokio-postgres + pgcrypto (bcrypt)"| DB[("PostgreSQL (External)")]
```

1. Saat web dibuka, frontend mengambil waktu server dari `GET /api/now` (`Asia/Jakarta`) untuk menentukan bulan aktif & tanggal default form transaksi, serta memverifikasi token tersimpan via `GET /api/me`.
2. Jika belum login, user masuk lewat `/api/login` (verifikasi hash bcrypt di PostgreSQL) atau mendaftar via `/api/register`.
3. Setelah masuk, setiap aksi di menu **Dashboard**, **Uang Masuk**, **Uang Keluar**, **Uang Pinjam**, **Riwayat**, dan **Pengguna** dikirim ke REST API Rust (`moneynotes-api`), yang memproses query terparameter ke PostgreSQL dan mengembalikan JSON ke UI WebAssembly.

---

## Struktur Proyek

```text
.
├── AGENTS.md             # Instruksi otomatis AI (entry point pemetaan kode)
├── PROJECT_MAP.md        # Peta detail file, baris, REST API, & skema DB
├── api/                  # Backend Rust (Axum + tokio-postgres)
│   └── src/              # main.rs, db.rs, handlers.rs
└── moneynotes/           # Frontend Rust (Leptos CSR WASM + Trunk)
    ├── index.html
    ├── style.css
    └── src/              # main.rs, api.rs, models.rs, charts.rs, dashboard.rs
```

---

## Cara Menjalankan

1. Pastikan Rust (`cargo`), target `wasm32-unknown-unknown`, dan `trunk` sudah terpasang:
   ```bash
   rustup target add wasm32-unknown-unknown
   cargo install trunk
   ```
2. Build frontend WASM:
   ```bash
   cd moneynotes
   trunk build --release
   ```
3. Jalankan backend API (sekaligus melayani static `dist/`), pastikan env `DATABASE_URL` sudah diset:
   ```bash
   cd ../api
   STATIC_DIR="../moneynotes/dist" DATABASE_URL="postgres://USER:PASSWORD@HOST:PORT/NAMA_DATABASE" cargo run --release
   ```
4. Aplikasi dapat diakses di `http://localhost:3030`.
