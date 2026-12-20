use crate::api::{api_delete, api_get, api_post, api_put, url_encode};
use crate::charts::{AnnualChart, DailyChart, WeeklyChart};
use crate::models::{
    current_today_ymd, days_in_month, format_rp, month_name, AsalPinjam, DashboardResponse,
    KeuanganItem, MenuTab, PinjamItem, RiwayatResponse, SessionUser, Wallet, MONTH_NAMES,
};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct KeuanganListResp {
    items: Vec<KeuanganItem>,
}

#[derive(Deserialize)]
struct PinjamListResp {
    items: Vec<PinjamItem>,
}

#[derive(Deserialize)]
struct UsersListResp {
    items: Vec<SessionUser>,
}

#[derive(Deserialize)]
struct ServerNowResp {
    year: i32,
    month: u32,
    day: u32,
}

#[derive(Deserialize)]
struct OkResp {
    #[allow(dead_code)]
    ok: bool,
}

#[derive(Deserialize)]
struct IdResp {
    #[allow(dead_code)]
    id: i64,
}

#[derive(Serialize)]
struct SaveKeuanganReq {
    wallet: String,
    kind: String,
    tanggal: String,
    keterangan: String,
    jumlah: i64,
}

#[derive(Serialize)]
struct SavePinjamReq {
    wallet: String,
    tanggal: String,
    keterangan: String,
    asal_pinjam: String,
    jumlah: i64,
}

#[derive(Serialize)]
struct CreateUserReq {
    username: String,
    password: String,
    role: String,
}

#[derive(Serialize)]
struct UpdateUserReq {
    username: String,
    password: Option<String>,
    role: String,
}

fn csv_escape(val: &str) -> String {
    if val.contains(',') || val.contains('"') || val.contains('\n') {
        format!("\"{}\"", val.replace('"', "\"\""))
    } else {
        val.to_string()
    }
}

#[component]
pub fn MoneyNotesApp(
    current_user: ReadSignal<SessionUser>,
    set_current_user: WriteSignal<Option<SessionUser>>,
    on_logout: Callback<()>,
) -> impl IntoView {
    let (active_tab, set_active_tab) = signal(MenuTab::Dashboard);
    let (selected_wallet, set_selected_wallet) = signal(Wallet::Utama);
    let (init_year, init_month, init_day) = current_today_ymd();
    let (selected_year, set_selected_year) = signal(init_year);
    let (selected_month, set_selected_month) = signal(init_month);
    let (selected_day, set_selected_day) = signal(init_day);
    let (notice, set_notice) = signal(Option::<(String, bool)>::None);

    // Sinkronkan tanggal aktif dengan waktu server (Asia/Jakarta)
    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(now) = api_get::<ServerNowResp>("/api/now").await {
                set_selected_year.set(now.year);
                set_selected_month.set(now.month.clamp(1, 12));
                set_selected_day.set(now.day.clamp(1, 31));
            }
        });
    });

    let show_notice = move |msg: String, is_err: bool| {
        set_notice.set(Some((msg, is_err)));
        set_timeout(
            move || set_notice.set(None),
            std::time::Duration::from_millis(2800),
        );
    };

    let is_admin = move || current_user.get().is_admin();

    Effect::new(move |_| {
        if active_tab.get() == MenuTab::Users && !is_admin() {
            set_active_tab.set(MenuTab::Dashboard);
        }
    });

    let main_tabs = [
        MenuTab::Dashboard,
        MenuTab::UangMasuk,
        MenuTab::UangKeluar,
        MenuTab::UangPinjam,
        MenuTab::Riwayat,
    ];

    view! {
        <div class="mn-shell">
            <aside class="mn-sidebar glass-panel no-print">
                <div class="mn-brand">
                    <div class="mn-logo">
                        <WalletIcon />
                    </div>
                    <div>
                        <div class="mn-brand-name">"MoneyNotes"</div>
                        <div class="mn-brand-sub">"PostgreSQL Connected"</div>
                    </div>
                </div>

                <nav class="mn-nav">
                    {main_tabs.into_iter().map(|tab| {
                        let is_active = move || active_tab.get() == tab;
                        view! {
                            <button
                                type="button"
                                class="mn-nav-item"
                                class:active=is_active
                                on:click=move |_| set_active_tab.set(tab)
                            >
                                <span class="mn-nav-icon">
                                    <TabIcon tab=tab />
                                </span>
                                <span>{tab.label()}</span>
                            </button>
                        }
                    }).collect_view()}

                    {move || if is_admin() {
                        let is_active = move || active_tab.get() == MenuTab::Users;
                        Some(view! {
                            <div class="mn-nav-divider">"Admin"</div>
                            <button
                                type="button"
                                class="mn-nav-item"
                                class:active=is_active
                                on:click=move |_| set_active_tab.set(MenuTab::Users)
                            >
                                <span class="mn-nav-icon">
                                    <TabIcon tab=MenuTab::Users />
                                </span>
                                <span>{MenuTab::Users.label()}</span>
                            </button>
                        })
                    } else {
                        None
                    }}
                </nav>

                <div class="mn-sidebar-footer">
                    <div class="mn-user-box">
                        <div class="mn-avatar">
                            {move || current_user.get().username.chars().next().unwrap_or('A').to_uppercase().to_string()}
                        </div>
                        <div class="mn-user-meta">
                            <div class="mn-user-name">{move || current_user.get().username}</div>
                            <div class="mn-user-role">
                                {move || if current_user.get().is_admin() { "Admin" } else { "User" }}
                            </div>
                        </div>
                    </div>
                    <button
                        type="button"
                        class="mn-logout-btn"
                        on:click=move |_| on_logout.run(())
                    >
                        "Keluar"
                    </button>
                </div>
            </aside>

            <main class="mn-main">
                <header class="mn-topbar glass-panel no-print">
                    <div>
                        <h1 class="mn-page-title">{move || active_tab.get().label()}</h1>
                        <p class="mn-page-sub">
                            {move || format!(
                                "Dompet: {} • Periode: {} {}",
                                selected_wallet.get().label(),
                                month_name(selected_month.get()),
                                selected_year.get()
                            )}
                        </p>
                    </div>

                    <div class="mn-period-controls">
                        <label class="mn-select-wrap">
                            <span>"Dompet"</span>
                            <select
                                prop:value=move || selected_wallet.get().code()
                                on:change=move |ev| {
                                    set_selected_wallet.set(Wallet::from_code(&event_target_value(&ev)));
                                }
                            >
                                {Wallet::ALL.into_iter().map(|w| {
                                    view! {
                                        <option value=w.code() prop:selected=move || selected_wallet.get() == w>
                                            {w.label()}
                                        </option>
                                    }
                                }).collect_view()}
                            </select>
                        </label>

                        <label class="mn-select-wrap">
                            <span>"Bulan"</span>
                            <select
                                prop:value=move || selected_month.get().to_string()
                                on:change=move |ev| {
                                    if let Ok(m) = event_target_value(&ev).parse::<u32>() {
                                        set_selected_month.set(m);
                                    }
                                }
                            >
                                {(1u32..=12).map(|m| {
                                    view! {
                                        <option value=m.to_string() prop:selected=move || selected_month.get() == m>
                                            {MONTH_NAMES[(m - 1) as usize]}
                                        </option>
                                    }
                                }).collect_view()}
                            </select>
                        </label>

                        <label class="mn-select-wrap">
                            <span>"Tahun"</span>
                            <select
                                prop:value=move || selected_year.get().to_string()
                                on:change=move |ev| {
                                    if let Ok(y) = event_target_value(&ev).parse::<i32>() {
                                        set_selected_year.set(y);
                                    }
                                }
                            >
                                {(init_year - 2..=init_year + 1).map(|y| {
                                    view! {
                                        <option value=y.to_string() prop:selected=move || selected_year.get() == y>
                                            {y.to_string()}
                                        </option>
                                    }
                                }).collect_view()}
                            </select>
                        </label>
                    </div>
                </header>

                <div class="mn-content">
                    {move || match active_tab.get() {
                        MenuTab::Dashboard => view! {
                            <DashboardView
                                wallet=selected_wallet
                                selected_year=selected_year
                                selected_month=selected_month
                                on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                            />
                        }.into_any(),
                        MenuTab::UangMasuk => view! {
                            <KeuanganPageView
                                is_masuk=true
                                wallet=selected_wallet
                                selected_year=selected_year
                                selected_month=selected_month
                                selected_day=selected_day
                                on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                            />
                        }.into_any(),
                        MenuTab::UangKeluar => view! {
                            <KeuanganPageView
                                is_masuk=false
                                wallet=selected_wallet
                                selected_year=selected_year
                                selected_month=selected_month
                                selected_day=selected_day
                                on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                            />
                        }.into_any(),
                        MenuTab::UangPinjam => view! {
                            <PinjamPageView
                                wallet=selected_wallet
                                selected_year=selected_year
                                selected_month=selected_month
                                selected_day=selected_day
                                on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                            />
                        }.into_any(),
                        MenuTab::Riwayat => view! {
                            <RiwayatView
                                wallet=selected_wallet
                                selected_year=selected_year
                                selected_month=selected_month
                                on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                            />
                        }.into_any(),
                        MenuTab::Users => {
                            if is_admin() {
                                view! {
                                    <UsersView
                                        current_user=current_user
                                        set_current_user=set_current_user
                                        on_notify=Callback::new(move |(m, e)| show_notice(m, e))
                                    />
                                }.into_any()
                            } else {
                                view! { <div></div> }.into_any()
                            }
                        }
                    }}
                </div>
            </main>

            {move || notice.get().map(|(msg, is_err)| view! {
                <div class=if is_err { "toast-banner toast-err no-print" } else { "toast-banner no-print" }>{msg}</div>
            })}
        </div>
    }
}

#[component]
fn DashboardView(
    wallet: ReadSignal<Wallet>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let (data, set_data) = signal(DashboardResponse::default());

    Effect::new(move |_| {
        let w = wallet.get().code();
        let y = selected_year.get();
        let m = selected_month.get();
        let url = format!("/api/dashboard?wallet={w}&year={y}&month={m}");
        spawn_local(async move {
            match api_get::<DashboardResponse>(&url).await {
                Ok(resp) => set_data.set(resp),
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    });

    let annual = Signal::derive(move || data.get().annual);
    let weekly = Signal::derive(move || data.get().weekly);
    let daily = Signal::derive(move || data.get().daily);

    view! {
        <div class="mn-stack">
            <section class="kpi-grid">
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-top">
                        <span class="kpi-label">"Saldo Terakhir (Kumulatif)"</span>
                        <span class="kpi-pill pill-blue">{move || format!("s.d {}", month_name(selected_month.get()))}</span>
                    </div>
                    <div class="kpi-value">{move || format_rp(data.get().saldo_kumulatif)}</div>
                    <div class="kpi-sub">
                        {move || {
                            let d = data.get();
                            format!("Selisih bulan ini: {}", format_rp(d.month_in - d.month_out))
                        }}
                    </div>
                </div>

                <div class="kpi-card kpi-masuk glass-panel">
                    <div class="kpi-top">
                        <span class="kpi-label">"Uang Masuk"</span>
                        <span class="kpi-pill pill-masuk">{move || month_name(selected_month.get())}</span>
                    </div>
                    <div class="kpi-value">{move || format_rp(data.get().month_in)}</div>
                    <div class="kpi-sub">
                        {move || format!("Total tahun {}: {}", selected_year.get(), format_rp(data.get().year_in))}
                    </div>
                </div>

                <div class="kpi-card kpi-keluar glass-panel">
                    <div class="kpi-top">
                        <span class="kpi-label">"Uang Keluar"</span>
                        <span class="kpi-pill pill-keluar">{move || month_name(selected_month.get())}</span>
                    </div>
                    <div class="kpi-value">{move || format_rp(data.get().month_out)}</div>
                    <div class="kpi-sub">
                        {move || format!("Total tahun {}: {}", selected_year.get(), format_rp(data.get().year_out))}
                    </div>
                </div>

                <div class="kpi-card kpi-pinjam glass-panel">
                    <div class="kpi-top">
                        <span class="kpi-label">"Uang Pinjam"</span>
                        <span class="kpi-pill pill-pinjam">{move || month_name(selected_month.get())}</span>
                    </div>
                    <div class="kpi-value">{move || format_rp(data.get().month_loan)}</div>
                    <div class="kpi-sub">
                        {move || format!("Total tahun {}: {}", selected_year.get(), format_rp(data.get().year_loan))}
                    </div>
                </div>
            </section>

            <AnnualChart
                annual=annual
                selected_year=selected_year
                selected_month=selected_month
            />

            <WeeklyChart
                weekly=weekly
                selected_year=selected_year
                selected_month=selected_month
            />

            <DailyChart
                daily=daily
                selected_year=selected_year
                selected_month=selected_month
            />
        </div>
    }
}

#[component]
fn KeuanganPageView(
    is_masuk: bool,
    wallet: ReadSignal<Wallet>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
    selected_day: ReadSignal<u32>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let label = if is_masuk { "Uang Masuk" } else { "Uang Keluar" };
    let kind = if is_masuk { "masuk" } else { "keluar" };
    let default_date = move || {
        let y = selected_year.get();
        let m = selected_month.get();
        let d = selected_day.get().clamp(1, days_in_month(y, m));
        format!("{:04}-{:02}-{:02}", y, m, d)
    };

    let (items, set_items) = signal(Vec::<KeuanganItem>::new());
    let (reload, set_reload) = signal(0u64);
    let (editing_id, set_editing_id) = signal(Option::<i64>::None);
    let (date_input, set_date_input) = signal(default_date());
    let (keterangan, set_keterangan) = signal(String::new());
    let (jumlah_input, set_jumlah_input) = signal(String::new());
    let (keyword, set_keyword) = signal(String::new());

    Effect::new(move |_| {
        if editing_id.get().is_none() {
            set_date_input.set(default_date());
        }
    });

    Effect::new(move |_| {
        let _ = reload.get();
        let w = wallet.get().code();
        let y = selected_year.get();
        let m = selected_month.get();
        let kw = url_encode(&keyword.get());
        let url = format!("/api/keuangan?wallet={w}&year={y}&month={m}&kind={kind}&keyword={kw}");
        spawn_local(async move {
            match api_get::<KeuanganListResp>(&url).await {
                Ok(resp) => set_items.set(resp.items),
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    });

    let stats = Memo::new(move |_| {
        let list = items.get();
        let count = list.len() as i64;
        let total: i64 = list
            .iter()
            .map(|t| if is_masuk { t.uang_masuk } else { t.uang_keluar })
            .sum();
        let avg = if count > 0 { total / count } else { 0 };
        (total, count, avg)
    });

    let reset_form = move || {
        set_editing_id.set(None);
        set_date_input.set(default_date());
        set_keterangan.set(String::new());
        set_jumlah_input.set(String::new());
    };

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let raw_amt = jumlah_input.get();
        if raw_amt.contains('-') {
            on_notify.run(("Nominal harus 1 atau lebih dan tidak boleh negatif".to_string(), true));
            return;
        }
        let clean_amt: i64 = raw_amt.trim().parse().unwrap_or(0);
        let ket = keterangan.get().trim().to_string();
        if clean_amt < 1 || ket.is_empty() {
            on_notify.run(("Isi keterangan dan nominal minimal 1".to_string(), true));
            return;
        }

        let payload = SaveKeuanganReq {
            wallet: wallet.get().code().to_string(),
            kind: kind.to_string(),
            tanggal: date_input.get(),
            keterangan: ket,
            jumlah: clean_amt,
        };
        let eid = editing_id.get();
        spawn_local(async move {
            let res = if let Some(id) = eid {
                api_put::<_, OkResp>(&format!("/api/keuangan/{id}"), &payload)
                    .await
                    .map(|_| if is_masuk { "Pemasukan berhasil diperbarui" } else { "Pengeluaran berhasil diperbarui" })
            } else {
                api_post::<_, IdResp>("/api/keuangan", &payload)
                    .await
                    .map(|_| if is_masuk { "Pemasukan berhasil ditambahkan" } else { "Pengeluaran berhasil ditambahkan" })
            };
            match res {
                Ok(msg) => {
                    reset_form();
                    set_reload.update(|n| *n += 1);
                    on_notify.run((msg.to_string(), false));
                }
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    };

    view! {
        <div class="mn-stack">
            <section class="strip-grid">
                <div class="kpi-card glass-panel" class:kpi-masuk=is_masuk class:kpi-keluar=!is_masuk>
                    <div class="kpi-label">{format!("Total {label} Periode Ini")}</div>
                    <div class="kpi-value">{move || format_rp(stats.get().0)}</div>
                </div>
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Jumlah Catatan"</div>
                    <div class="kpi-value">{move || format!("{} transaksi", stats.get().1)}</div>
                </div>
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Rata-rata per Catatan"</div>
                    <div class="kpi-value">{move || format_rp(stats.get().2)}</div>
                </div>
            </section>

            <section class="glass-panel tx-form-card">
                <div class="tx-header-row">
                    <div>
                        <h3 class="chart-title">
                            {move || if editing_id.get().is_some() {
                                format!("Edit {label}")
                            } else {
                                format!("Tambah {label}")
                            }}
                        </h3>
                        <p class="chart-subtitle">
                            {move || format!("Tersimpan langsung ke PostgreSQL ({})", wallet.get().label())}
                        </p>
                    </div>
                </div>

                <form class="tx-form-grid tx-form-keuangan" on:submit=on_submit>
                    <input
                        type="date"
                        class="mn-input"
                        prop:value=move || date_input.get()
                        on:input=move |ev| set_date_input.set(event_target_value(&ev))
                    />
                    <input
                        type="text"
                        class="mn-input"
                        placeholder="Keterangan..."
                        prop:value=move || keterangan.get()
                        on:input=move |ev| set_keterangan.set(event_target_value(&ev))
                    />
                    <input
                        type="number"
                        class="mn-input"
                        placeholder="Nominal (Rp)"
                        min="1"
                        prop:value=move || jumlah_input.get()
                        on:input=move |ev| set_jumlah_input.set(event_target_value(&ev))
                    />
                    <div class="tx-form-actions">
                        <button type="submit" class="mn-btn-primary">
                            {move || if editing_id.get().is_some() { "Simpan Perubahan" } else { "+ Simpan" }}
                        </button>
                        {move || if editing_id.get().is_some() {
                            Some(view! {
                                <button type="button" class="btn-ghost" on:click=move |_| reset_form()>
                                    "Batal"
                                </button>
                            })
                        } else {
                            None
                        }}
                    </div>
                </form>
            </section>

            <section class="glass-panel tx-table-card">
                <div class="riwayat-toolbar">
                    <h3 class="chart-title">
                        {move || format!("Daftar {label} — {} {}", month_name(selected_month.get()), selected_year.get())}
                    </h3>
                    <input
                        type="text"
                        class="mn-input mn-search"
                        placeholder="Cari keterangan / tanggal..."
                        prop:value=move || keyword.get()
                        on:input=move |ev| set_keyword.set(event_target_value(&ev))
                    />
                </div>

                <div class="tx-table-wrap">
                    <table class="tx-table">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Tanggal"</th>
                                <th>"Keterangan"</th>
                                <th>"Nominal"</th>
                                <th>"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = items.get();
                                if list.is_empty() {
                                    return view! {
                                        <tr>
                                            <td colspan="5" class="empty-row">
                                                "Belum ada data pada periode ini."
                                            </td>
                                        </tr>
                                    }.into_any();
                                }
                                list.into_iter().enumerate().map(|(idx, tx)| {
                                    let id = tx.id;
                                    let amt = if is_masuk { tx.uang_masuk } else { tx.uang_keluar };
                                    let d_str = tx.tanggal.clone();
                                    let ket = tx.keterangan.clone();
                                    view! {
                                        <tr>
                                            <td>{(idx + 1).to_string()}</td>
                                            <td>{d_str.clone()}</td>
                                            <td>{ket.clone()}</td>
                                            <td class="num-col">{format_rp(amt)}</td>
                                            <td class="action-cell">
                                                <button
                                                    type="button"
                                                    class="btn-edit"
                                                    on:click=move |_| {
                                                        set_editing_id.set(Some(id));
                                                        set_date_input.set(d_str.clone());
                                                        set_keterangan.set(ket.clone());
                                                        set_jumlah_input.set(amt.to_string());
                                                    }
                                                >
                                                    "Edit"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn-delete"
                                                    on:click=move |_| {
                                                        let w = wallet.get().code();
                                                        spawn_local(async move {
                                                            match api_delete::<OkResp>(&format!("/api/keuangan/{id}?wallet={w}")).await {
                                                                Ok(_) => {
                                                                    if editing_id.get() == Some(id) {
                                                                        reset_form();
                                                                    }
                                                                    set_reload.update(|n| *n += 1);
                                                                    on_notify.run(("Data dihapus".to_string(), false));
                                                                }
                                                                Err(msg) => on_notify.run((msg, true)),
                                                            }
                                                        });
                                                    }
                                                >
                                                    "Hapus"
                                                </button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            }}
                        </tbody>
                        <tfoot>
                            <tr>
                                <td colspan="3" class="foot-label">{format!("Total {label}")}</td>
                                <td colspan="2" class="num-col">{move || format_rp(stats.get().0)}</td>
                            </tr>
                        </tfoot>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
fn PinjamPageView(
    wallet: ReadSignal<Wallet>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
    selected_day: ReadSignal<u32>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let default_date = move || {
        let y = selected_year.get();
        let m = selected_month.get();
        let d = selected_day.get().clamp(1, days_in_month(y, m));
        format!("{:04}-{:02}-{:02}", y, m, d)
    };

    let (items, set_items) = signal(Vec::<PinjamItem>::new());
    let (reload, set_reload) = signal(0u64);
    let (editing_id, set_editing_id) = signal(Option::<i64>::None);
    let (date_input, set_date_input) = signal(default_date());
    let (asal_input, set_asal_input) = signal(AsalPinjam::Orang);
    let (keterangan, set_keterangan) = signal(String::new());
    let (jumlah_input, set_jumlah_input) = signal(String::new());
    let (keyword, set_keyword) = signal(String::new());

    Effect::new(move |_| {
        if editing_id.get().is_none() {
            set_date_input.set(default_date());
        }
    });

    Effect::new(move |_| {
        let _ = reload.get();
        let w = wallet.get().code();
        let y = selected_year.get();
        let m = selected_month.get();
        let kw = url_encode(&keyword.get());
        let url = format!("/api/pinjam?wallet={w}&year={y}&month={m}&keyword={kw}");
        spawn_local(async move {
            match api_get::<PinjamListResp>(&url).await {
                Ok(resp) => set_items.set(resp.items),
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    });

    let stats = Memo::new(move |_| {
        let list = items.get();
        let count = list.len() as i64;
        let total: i64 = list.iter().map(|t| t.jumlah).sum();
        let avg = if count > 0 { total / count } else { 0 };
        (total, count, avg)
    });

    let reset_form = move || {
        set_editing_id.set(None);
        set_date_input.set(default_date());
        set_asal_input.set(AsalPinjam::Orang);
        set_keterangan.set(String::new());
        set_jumlah_input.set(String::new());
    };

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let raw_amt = jumlah_input.get();
        if raw_amt.contains('-') {
            on_notify.run(("Nominal harus 1 atau lebih dan tidak boleh negatif".to_string(), true));
            return;
        }
        let clean_amt: i64 = raw_amt.trim().parse().unwrap_or(0);
        let ket = keterangan.get().trim().to_string();
        if clean_amt < 1 || ket.is_empty() {
            on_notify.run(("Isi keterangan dan nominal minimal 1".to_string(), true));
            return;
        }

        let payload = SavePinjamReq {
            wallet: wallet.get().code().to_string(),
            tanggal: date_input.get(),
            keterangan: ket,
            asal_pinjam: asal_input.get().label().to_string(),
            jumlah: clean_amt,
        };
        let eid = editing_id.get();
        spawn_local(async move {
            let res = if let Some(id) = eid {
                api_put::<_, OkResp>(&format!("/api/pinjam/{id}"), &payload)
                    .await
                    .map(|_| "Pinjaman berhasil diperbarui")
            } else {
                api_post::<_, IdResp>("/api/pinjam", &payload)
                    .await
                    .map(|_| "Pinjaman berhasil ditambahkan")
            };
            match res {
                Ok(msg) => {
                    reset_form();
                    set_reload.update(|n| *n += 1);
                    on_notify.run((msg.to_string(), false));
                }
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    };

    view! {
        <div class="mn-stack">
            <section class="strip-grid">
                <div class="kpi-card kpi-pinjam glass-panel">
                    <div class="kpi-label">"Total Pinjaman Periode Ini"</div>
                    <div class="kpi-value">{move || format_rp(stats.get().0)}</div>
                </div>
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Jumlah Catatan"</div>
                    <div class="kpi-value">{move || format!("{} pinjaman", stats.get().1)}</div>
                </div>
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Rata-rata Pinjaman"</div>
                    <div class="kpi-value">{move || format_rp(stats.get().2)}</div>
                </div>
            </section>

            <section class="glass-panel tx-form-card">
                <div class="tx-header-row">
                    <div>
                        <h3 class="chart-title">
                            {move || if editing_id.get().is_some() { "Edit Catatan Pinjaman" } else { "Tambah Catatan Pinjaman" }}
                        </h3>
                        <p class="chart-subtitle">"Catatan pinjaman terpisah dari saldo utama dan tersimpan di PostgreSQL"</p>
                    </div>
                </div>

                <form class="tx-form-grid tx-form-pinjam" on:submit=on_submit>
                    <input
                        type="date"
                        class="mn-input"
                        prop:value=move || date_input.get()
                        on:input=move |ev| set_date_input.set(event_target_value(&ev))
                    />
                    <select
                        class="mn-input"
                        prop:value=move || asal_input.get().label()
                        on:change=move |ev| set_asal_input.set(AsalPinjam::from_str(&event_target_value(&ev)))
                    >
                        {AsalPinjam::ALL.into_iter().map(|opt| {
                            view! { <option value=opt.label()>{opt.label()}</option> }
                        }).collect_view()}
                    </select>
                    <input
                        type="text"
                        class="mn-input"
                        placeholder="Keterangan pinjaman..."
                        prop:value=move || keterangan.get()
                        on:input=move |ev| set_keterangan.set(event_target_value(&ev))
                    />
                    <input
                        type="number"
                        class="mn-input"
                        placeholder="Jumlah (Rp)"
                        min="1"
                        prop:value=move || jumlah_input.get()
                        on:input=move |ev| set_jumlah_input.set(event_target_value(&ev))
                    />
                    <div class="tx-form-actions">
                        <button type="submit" class="mn-btn-primary">
                            {move || if editing_id.get().is_some() { "Simpan Perubahan" } else { "+ Simpan" }}
                        </button>
                        {move || if editing_id.get().is_some() {
                            Some(view! {
                                <button type="button" class="btn-ghost" on:click=move |_| reset_form()>
                                    "Batal"
                                </button>
                            })
                        } else {
                            None
                        }}
                    </div>
                </form>
            </section>

            <section class="glass-panel tx-table-card">
                <div class="riwayat-toolbar">
                    <h3 class="chart-title">
                        {move || format!("Daftar Pinjaman — {} {}", month_name(selected_month.get()), selected_year.get())}
                    </h3>
                    <input
                        type="text"
                        class="mn-input mn-search"
                        placeholder="Cari asal pinjam / keterangan..."
                        prop:value=move || keyword.get()
                        on:input=move |ev| set_keyword.set(event_target_value(&ev))
                    />
                </div>

                <div class="tx-table-wrap">
                    <table class="tx-table">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Tanggal"</th>
                                <th>"Asal Pinjam"</th>
                                <th>"Keterangan"</th>
                                <th>"Jumlah"</th>
                                <th>"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = items.get();
                                if list.is_empty() {
                                    return view! {
                                        <tr>
                                            <td colspan="6" class="empty-row">
                                                "Belum ada pinjaman pada periode ini."
                                            </td>
                                        </tr>
                                    }.into_any();
                                }
                                list.into_iter().enumerate().map(|(idx, tx)| {
                                    let id = tx.id;
                                    let d_str = tx.tanggal.clone();
                                    let asal = tx.asal_pinjam.clone();
                                    let ket = tx.keterangan.clone();
                                    let amt = tx.jumlah;
                                    view! {
                                        <tr>
                                            <td>{(idx + 1).to_string()}</td>
                                            <td>{d_str.clone()}</td>
                                            <td><span class="badge badge-pinjam">{asal.clone()}</span></td>
                                            <td>{ket.clone()}</td>
                                            <td class="num-col">{format_rp(amt)}</td>
                                            <td class="action-cell">
                                                <button
                                                    type="button"
                                                    class="btn-edit"
                                                    on:click=move |_| {
                                                        set_editing_id.set(Some(id));
                                                        set_date_input.set(d_str.clone());
                                                        set_asal_input.set(AsalPinjam::from_str(&asal));
                                                        set_keterangan.set(ket.clone());
                                                        set_jumlah_input.set(amt.to_string());
                                                    }
                                                >
                                                    "Edit"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn-delete"
                                                    on:click=move |_| {
                                                        let w = wallet.get().code();
                                                        spawn_local(async move {
                                                            match api_delete::<OkResp>(&format!("/api/pinjam/{id}?wallet={w}")).await {
                                                                Ok(_) => {
                                                                    if editing_id.get() == Some(id) {
                                                                        reset_form();
                                                                    }
                                                                    set_reload.update(|n| *n += 1);
                                                                    on_notify.run(("Pinjaman dihapus".to_string(), false));
                                                                }
                                                                Err(msg) => on_notify.run((msg, true)),
                                                            }
                                                        });
                                                    }
                                                >
                                                    "Hapus"
                                                </button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            }}
                        </tbody>
                        <tfoot>
                            <tr>
                                <td colspan="4" class="foot-label">"Total Uang Pinjam"</td>
                                <td colspan="2" class="num-col">{move || format_rp(stats.get().0)}</td>
                            </tr>
                        </tfoot>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
fn RiwayatView(
    wallet: ReadSignal<Wallet>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let default_start = move || format!("{:04}-{:02}-01", selected_year.get(), selected_month.get());
    let default_end = move || {
        let y = selected_year.get();
        let m = selected_month.get();
        format!("{:04}-{:02}-{:02}", y, m, days_in_month(y, m))
    };

    let (start_date, set_start_date) = signal(default_start());
    let (end_date, set_end_date) = signal(default_end());
    let (keyword, set_keyword) = signal(String::new());
    let (data, set_data) = signal(RiwayatResponse::default());

    Effect::new(move |_| {
        set_start_date.set(default_start());
        set_end_date.set(default_end());
    });

    Effect::new(move |_| {
        let w = wallet.get().code();
        let s = start_date.get();
        let e = end_date.get();
        let kw = url_encode(&keyword.get());
        let url = format!("/api/riwayat?wallet={w}&start={s}&end={e}&keyword={kw}");
        spawn_local(async move {
            match api_get::<RiwayatResponse>(&url).await {
                Ok(resp) => set_data.set(resp),
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    });

    let csv_href = move || {
        let d = data.get();
        let mut csv = String::from("\u{FEFF}No,Tanggal,Keterangan,Uang Masuk,Uang Keluar\n");
        for (idx, tx) in d.items.iter().enumerate() {
            csv.push_str(&format!(
                "{},{},{},{},{}\n",
                idx + 1,
                tx.tanggal,
                csv_escape(&tx.keterangan),
                tx.uang_masuk,
                tx.uang_keluar
            ));
        }
        csv.push_str(&format!(",,Total Periode Ini,{},{}\n", d.total_in, d.total_out));
        csv.push_str(&format!(",,Sisa Uang Kumulatif,{},\n", d.sisa_kumulatif));
        format!("data:text/csv;charset=utf-8,{}", url_encode(&csv))
    };

    let csv_filename = move || {
        format!(
            "Laporan_Keuangan_{}_sd_{}.csv",
            start_date.get(),
            end_date.get()
        )
    };

    view! {
        <div class="mn-stack">
            <div class="print-only-header">
                <h2>"MoneyNotes — Laporan Keuangan"</h2>
                <p>
                    {move || format!(
                        "Dompet: {} • Periode: {} s.d {}",
                        wallet.get().label(),
                        start_date.get(),
                        end_date.get()
                    )}
                </p>
            </div>

            <section class="glass-panel tx-form-card no-print">
                <div class="riwayat-toolbar">
                    <div class="riwayat-right">
                        <label class="mn-select-wrap">
                            <span>"Dari"</span>
                            <input
                                type="date"
                                class="mn-date-inline"
                                prop:value=move || start_date.get()
                                on:input=move |ev| set_start_date.set(event_target_value(&ev))
                            />
                        </label>
                        <label class="mn-select-wrap">
                            <span>"s.d"</span>
                            <input
                                type="date"
                                class="mn-date-inline"
                                prop:value=move || end_date.get()
                                on:input=move |ev| set_end_date.set(event_target_value(&ev))
                            />
                        </label>
                        <input
                            type="text"
                            class="mn-input mn-search"
                            placeholder="Cari riwayat..."
                            prop:value=move || keyword.get()
                            on:input=move |ev| set_keyword.set(event_target_value(&ev))
                        />
                    </div>

                    <div class="tx-form-actions">
                        <a
                            class="mn-btn-primary mn-link-btn"
                            href=csv_href
                            download=csv_filename
                        >
                            "Ekspor Excel (.csv)"
                        </a>
                        <button
                            type="button"
                            class="btn-ghost"
                            on:click=move |_| {
                                if let Some(w) = web_sys::window() {
                                    if w.print().is_err() {
                                        on_notify.run(("Browser tidak dapat membuka dialog cetak.".to_string(), true));
                                    }
                                }
                            }
                        >
                            "Cetak / PDF"
                        </button>
                    </div>
                </div>
            </section>

            <section class="strip-grid">
                <div class="kpi-card kpi-masuk glass-panel">
                    <div class="kpi-label">"Uang Masuk Periode Ini"</div>
                    <div class="kpi-value">{move || format_rp(data.get().total_in)}</div>
                </div>
                <div class="kpi-card kpi-keluar glass-panel">
                    <div class="kpi-label">"Uang Keluar Periode Ini"</div>
                    <div class="kpi-value">{move || format_rp(data.get().total_out)}</div>
                </div>
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Sisa Uang Kumulatif"</div>
                    <div class="kpi-value">{move || format_rp(data.get().sisa_kumulatif)}</div>
                    <div class="kpi-sub">{move || format!("Akumulasi s.d {}", end_date.get())}</div>
                </div>
            </section>

            <section class="glass-panel tx-table-card">
                <div class="tx-header-row">
                    <h3 class="chart-title">
                        {move || format!("Riwayat Transaksi ({} s.d {})", start_date.get(), end_date.get())}
                    </h3>
                </div>
                <div class="tx-table-wrap">
                    <table class="tx-table">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Tanggal"</th>
                                <th>"Keterangan"</th>
                                <th>"Uang Masuk"</th>
                                <th>"Uang Keluar"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let d = data.get();
                                if d.items.is_empty() {
                                    return view! {
                                        <tr>
                                            <td colspan="5" class="empty-row">
                                                "Tidak ada transaksi pada rentang tanggal ini."
                                            </td>
                                        </tr>
                                    }.into_any();
                                }
                                d.items.into_iter().enumerate().map(|(idx, tx)| {
                                    let masuk_txt = if tx.uang_masuk > 0 { format_rp(tx.uang_masuk) } else { "-".to_string() };
                                    let keluar_txt = if tx.uang_keluar > 0 { format_rp(tx.uang_keluar) } else { "-".to_string() };
                                    view! {
                                        <tr>
                                            <td>{(idx + 1).to_string()}</td>
                                            <td>{tx.tanggal}</td>
                                            <td>{tx.keterangan}</td>
                                            <td class="num-col val-masuk">{masuk_txt}</td>
                                            <td class="num-col val-keluar">{keluar_txt}</td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            }}
                        </tbody>
                        <tfoot>
                            <tr>
                                <td colspan="3" class="foot-label">"Total Periode Ini"</td>
                                <td class="num-col val-masuk">{move || format_rp(data.get().total_in)}</td>
                                <td class="num-col val-keluar">{move || format_rp(data.get().total_out)}</td>
                            </tr>
                            <tr>
                                <td colspan="3" class="foot-label">"Sisa Uang Kumulatif"</td>
                                <td colspan="2" class="num-col">{move || format_rp(data.get().sisa_kumulatif)}</td>
                            </tr>
                        </tfoot>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
fn UsersView(
    current_user: ReadSignal<SessionUser>,
    set_current_user: WriteSignal<Option<SessionUser>>,
    on_notify: Callback<(String, bool)>,
) -> impl IntoView {
    let (users, set_users) = signal(Vec::<SessionUser>::new());
    let (reload, set_reload) = signal(0u64);
    let (editing_id, set_editing_id) = signal(Option::<i64>::None);
    let (uname, set_uname) = signal(String::new());
    let (upass, set_upass) = signal(String::new());
    let (urole, set_urole) = signal("user".to_string());

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<UsersListResp>("/api/users").await {
                Ok(resp) => set_users.set(resp.items),
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    });

    let counts = Memo::new(move |_| {
        let all = users.get();
        let total = all.len();
        let admins = all.iter().filter(|u| u.is_admin()).count();
        let regular = total - admins;
        (total, admins, regular)
    });

    let reset_form = move || {
        set_editing_id.set(None);
        set_uname.set(String::new());
        set_upass.set(String::new());
        set_urole.set("user".to_string());
    };

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let clean_name = uname.get().trim().to_string();
        let pass = upass.get();
        let role = urole.get();

        if clean_name.is_empty() {
            on_notify.run(("Username wajib diisi".to_string(), true));
            return;
        }

        let eid = editing_id.get();
        if eid.is_none() && pass.is_empty() {
            on_notify.run(("Password wajib diisi untuk pengguna baru".to_string(), true));
            return;
        }

        let self_id = current_user.get().id;
        spawn_local(async move {
            let res = if let Some(id) = eid {
                let req = UpdateUserReq {
                    username: clean_name.clone(),
                    password: if pass.is_empty() { None } else { Some(pass) },
                    role: role.clone(),
                };
                api_put::<_, OkResp>(&format!("/api/users/{id}"), &req)
                    .await
                    .map(|_| {
                        if id == self_id {
                            set_current_user.set(Some(SessionUser {
                                id,
                                username: clean_name,
                                role,
                            }));
                        }
                        "Data pengguna diperbarui"
                    })
            } else {
                let req = CreateUserReq {
                    username: clean_name,
                    password: pass,
                    role,
                };
                api_post::<_, IdResp>("/api/users", &req)
                    .await
                    .map(|_| "Pengguna berhasil ditambahkan")
            };
            match res {
                Ok(msg) => {
                    reset_form();
                    set_reload.update(|n| *n += 1);
                    on_notify.run((msg.to_string(), false));
                }
                Err(msg) => on_notify.run((msg, true)),
            }
        });
    };

    view! {
        <div class="mn-stack">
            <section class="strip-grid">
                <div class="kpi-card kpi-saldo glass-panel">
                    <div class="kpi-label">"Total Akun Terdaftar"</div>
                    <div class="kpi-value">{move || format!("{} akun", counts.get().0)}</div>
                </div>
                <div class="kpi-card kpi-masuk glass-panel">
                    <div class="kpi-label">"Peran Admin"</div>
                    <div class="kpi-value">{move || format!("{} admin", counts.get().1)}</div>
                </div>
                <div class="kpi-card kpi-pinjam glass-panel">
                    <div class="kpi-label">"Peran User"</div>
                    <div class="kpi-value">{move || format!("{} pengguna", counts.get().2)}</div>
                </div>
            </section>

            <section class="glass-panel tx-form-card">
                <div class="tx-header-row">
                    <h3 class="chart-title">
                        {move || if editing_id.get().is_some() { "Edit Pengguna" } else { "Tambah Pengguna" }}
                    </h3>
                </div>
                <form class="tx-form-grid tx-form-keuangan" on:submit=on_submit>
                    <input
                        type="text"
                        class="mn-input"
                        placeholder="Username"
                        prop:value=move || uname.get()
                        on:input=move |ev| set_uname.set(event_target_value(&ev))
                    />
                    <input
                        type="password"
                        class="mn-input"
                        placeholder=move || if editing_id.get().is_some() { "Password baru (opsional)" } else { "Password" }
                        prop:value=move || upass.get()
                        on:input=move |ev| set_upass.set(event_target_value(&ev))
                    />
                    <select
                        class="mn-input"
                        prop:value=move || urole.get()
                        on:change=move |ev| set_urole.set(event_target_value(&ev))
                    >
                        <option value="user">"User"</option>
                        <option value="admin">"Admin"</option>
                    </select>
                    <div class="tx-form-actions">
                        <button type="submit" class="mn-btn-primary">
                            {move || if editing_id.get().is_some() { "Simpan Perubahan" } else { "+ Tambah Pengguna" }}
                        </button>
                        {move || if editing_id.get().is_some() {
                            Some(view! {
                                <button type="button" class="btn-ghost" on:click=move |_| reset_form()>
                                    "Batal"
                                </button>
                            })
                        } else {
                            None
                        }}
                    </div>
                </form>
            </section>

            <section class="glass-panel tx-table-card">
                <h3 class="chart-title" style="margin-bottom: 14px;">"Daftar Akun Pengguna"</h3>
                <div class="tx-table-wrap">
                    <table class="tx-table">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Username"</th>
                                <th>"Peran"</th>
                                <th>"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let active_uid = current_user.get().id;
                                users.get().into_iter().enumerate().map(|(idx, u)| {
                                    let uid = u.id;
                                    let name = u.username.clone();
                                    let role = u.role.clone();
                                    let is_adm = u.is_admin();
                                    let is_self = uid == active_uid;
                                    view! {
                                        <tr>
                                            <td>{(idx + 1).to_string()}</td>
                                            <td>{name.clone()}</td>
                                            <td>
                                                <span class=if is_adm { "badge badge-masuk" } else { "cat-pill" }>
                                                    {if is_adm { "Admin" } else { "User" }}
                                                </span>
                                            </td>
                                            <td class="action-cell">
                                                <button
                                                    type="button"
                                                    class="btn-edit"
                                                    on:click=move |_| {
                                                        set_editing_id.set(Some(uid));
                                                        set_uname.set(name.clone());
                                                        set_upass.set(String::new());
                                                        set_urole.set(role.clone());
                                                    }
                                                >
                                                    "Edit"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn-delete"
                                                    on:click=move |_| {
                                                        if is_self {
                                                            on_notify.run(("Akun yang sedang dipakai tidak bisa dihapus".to_string(), true));
                                                            return;
                                                        }
                                                        spawn_local(async move {
                                                            match api_delete::<OkResp>(&format!("/api/users/{uid}")).await {
                                                                Ok(_) => {
                                                                    if editing_id.get() == Some(uid) {
                                                                        reset_form();
                                                                    }
                                                                    set_reload.update(|n| *n += 1);
                                                                    on_notify.run(("Pengguna dihapus".to_string(), false));
                                                                }
                                                                Err(msg) => on_notify.run((msg, true)),
                                                            }
                                                        });
                                                    }
                                                >
                                                    "Hapus"
                                                </button>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()
                            }}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

#[component]
fn WalletIcon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1" />
            <path d="M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4" />
        </svg>
    }
}

#[component]
fn TabIcon(tab: MenuTab) -> impl IntoView {
    match tab {
        MenuTab::Dashboard => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="3" width="7" height="9" rx="1.5" />
                <rect x="14" y="3" width="7" height="5" rx="1.5" />
                <rect x="14" y="12" width="7" height="9" rx="1.5" />
                <rect x="3" y="16" width="7" height="5" rx="1.5" />
            </svg>
        }.into_any(),
        MenuTab::UangMasuk => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12 5v14" />
                <path d="m19 12-7 7-7-7" />
            </svg>
        }.into_any(),
        MenuTab::UangKeluar => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12 19V5" />
                <path d="m5 12 7-7 7 7" />
            </svg>
        }.into_any(),
        MenuTab::UangPinjam => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <path d="M16 3h5v5" />
                <path d="M8 3H3v5" />
                <path d="M12 22v-8.3a4 4 0 0 0-1.172-2.872L3 3" />
                <path d="m15 9 6-6" />
            </svg>
        }.into_any(),
        MenuTab::Riwayat => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                <path d="M3 3v5h5" />
                <path d="M12 7v5l4 2" />
            </svg>
        }.into_any(),
        MenuTab::Users => view! {
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
                <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
                <circle cx="9" cy="7" r="4" />
                <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
                <path d="M16 3.13a4 4 0 0 1 0 7.75" />
            </svg>
        }.into_any(),
    }
}
