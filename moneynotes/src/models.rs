use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuTab {
    Dashboard,
    UangMasuk,
    UangKeluar,
    UangPinjam,
    Riwayat,
    Users,
}

impl MenuTab {
    pub fn label(self) -> &'static str {
        match self {
            MenuTab::Dashboard => "Dashboard",
            MenuTab::UangMasuk => "Uang Masuk",
            MenuTab::UangKeluar => "Uang Keluar",
            MenuTab::UangPinjam => "Uang Pinjam",
            MenuTab::Riwayat => "Riwayat",
            MenuTab::Users => "Pengguna",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wallet {
    Utama,
    Bri,
    Dana,
}

impl Wallet {
    pub const ALL: [Wallet; 3] = [Wallet::Utama, Wallet::Bri, Wallet::Dana];

    pub fn code(self) -> &'static str {
        match self {
            Wallet::Utama => "utama",
            Wallet::Bri => "bri",
            Wallet::Dana => "dana",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Wallet::Utama => "Utama (BCA)",
            Wallet::Bri => "BRI",
            Wallet::Dana => "DANA",
        }
    }

    pub fn from_code(raw: &str) -> Self {
        match raw {
            "bri" => Wallet::Bri,
            "dana" => Wallet::Dana,
            _ => Wallet::Utama,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AsalPinjam {
    Orang,
    BankJago,
    BankBca,
    BankSeaBank,
    BankBri,
    Dana,
    GoPay,
}

impl AsalPinjam {
    pub const ALL: [AsalPinjam; 7] = [
        AsalPinjam::Orang,
        AsalPinjam::BankJago,
        AsalPinjam::BankBca,
        AsalPinjam::BankSeaBank,
        AsalPinjam::BankBri,
        AsalPinjam::Dana,
        AsalPinjam::GoPay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AsalPinjam::Orang => "Orang",
            AsalPinjam::BankJago => "Bank Jago",
            AsalPinjam::BankBca => "Bank BCA",
            AsalPinjam::BankSeaBank => "Bank SeaBank",
            AsalPinjam::BankBri => "Bank BRI",
            AsalPinjam::Dana => "DANA",
            AsalPinjam::GoPay => "GoPay",
        }
    }

    pub fn from_str(val: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|opt| opt.label() == val)
            .unwrap_or(AsalPinjam::Orang)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionUser {
    pub id: i64,
    pub username: String,
    pub role: String,
}

impl SessionUser {
    pub fn is_admin(&self) -> bool {
        self.role.eq_ignore_ascii_case("admin")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BucketPoint {
    pub masuk: i64,
    pub keluar: i64,
    pub pinjam: i64,
}

impl BucketPoint {
    pub fn max_val(self) -> i64 {
        self.masuk.max(self.keluar).max(self.pinjam)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeuanganItem {
    pub id: i64,
    pub user_id: i64,
    pub tanggal: String,
    pub keterangan: String,
    pub uang_masuk: i64,
    pub uang_keluar: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinjamItem {
    pub id: i64,
    pub user_id: i64,
    pub tanggal: String,
    pub keterangan: String,
    pub asal_pinjam: String,
    pub jumlah: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RiwayatResponse {
    pub items: Vec<KeuanganItem>,
    pub total_in: i64,
    pub total_out: i64,
    pub sisa_kumulatif: i64,
}

pub const MONTH_NAMES: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

pub const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

pub fn current_today_ymd() -> (i32, u32, u32) {
    let now = js_sys::Date::new_0();
    let y = now.get_full_year() as i32;
    let m = (now.get_month() + 1).clamp(1, 12);
    let d = now.get_date().clamp(1, 31);
    (y, m, d)
}

pub fn month_name(month: u32) -> &'static str {
    MONTH_NAMES
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("Januari")
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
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

pub fn format_rp(amount: i64) -> String {
    let negative = amount < 0;
    let abs_str = amount.abs().to_string();
    let mut out = String::with_capacity(abs_str.len() + 8);
    for (idx, ch) in abs_str.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if negative {
        format!("-Rp {formatted}")
    } else {
        format!("Rp {formatted}")
    }
}

pub fn format_compact_rp(amount: i64) -> String {
    let abs = amount.abs();
    if abs >= 1_000_000 {
        let jt = abs as f64 / 1_000_000.0;
        if (jt - jt.round()).abs() < 0.05 {
            format!("{:.0}jt", jt)
        } else {
            format!("{:.1}jt", jt)
        }
    } else if abs >= 1_000 {
        format!("{}rb", abs / 1_000)
    } else {
        format!("{abs}")
    }
}
