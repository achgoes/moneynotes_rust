use crate::models::{
    days_in_month, format_compact_rp, format_rp, month_name, BucketPoint, MONTH_SHORT,
};
use leptos::prelude::*;

fn chart_legend() -> impl IntoView {
    view! {
        <div class="chart-legend">
            <span class="legend-item">
                <span class="legend-dot dot-masuk"></span>
                "Uang Masuk"
            </span>
            <span class="legend-item">
                <span class="legend-dot dot-keluar"></span>
                "Uang Keluar"
            </span>
            <span class="legend-item">
                <span class="legend-dot dot-pinjam"></span>
                "Uang Pinjam"
            </span>
        </div>
    }
}

fn build_spline_paths(pts: &[(f64, f64)], min_y: f64, base_y: f64) -> (String, String) {
    if pts.is_empty() {
        return (String::new(), String::new());
    }
    if pts.len() == 1 {
        let (x, y) = pts[0];
        let line = format!("M {x:.1},{y:.1}");
        let area = format!("M {x:.1},{base_y:.1} L {x:.1},{y:.1} L {x:.1},{base_y:.1} Z");
        return (line, area);
    }

    let mut line = format!("M {:.1},{:.1}", pts[0].0, pts[0].1);
    let last = pts.len() - 1;

    for i in 0..last {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 <= last { pts[i + 2] } else { pts[last] };

        let cx1 = p1.0 + (p2.0 - p0.0) / 6.0;
        let cx2 = p2.0 - (p3.0 - p1.0) / 6.0;

        let (cy1, cy2) = if (p1.1 - base_y).abs() < 0.1 && (p2.1 - base_y).abs() < 0.1 {
            (base_y, base_y)
        } else {
            (
                (p1.1 + (p2.1 - p0.1) / 6.0).clamp(min_y, base_y),
                (p2.1 - (p3.1 - p1.1) / 6.0).clamp(min_y, base_y),
            )
        };

        line.push_str(&format!(
            " C {cx1:.1},{cy1:.1} {cx2:.1},{cy2:.1} {:.1},{:.1}",
            p2.0, p2.1
        ));
    }

    let first_x = pts[0].0;
    let last_x = pts[last].0;
    let area = format!("{line} L {last_x:.1},{base_y:.1} L {first_x:.1},{base_y:.1} Z");
    (line, area)
}

#[derive(Clone)]
struct ChartSlot {
    label: String,
    totals: BucketPoint,
}

fn render_spline_svg(
    id_prefix: &'static str,
    slots: Vec<ChartSlot>,
    hovered_idx: ReadSignal<Option<usize>>,
    selected_idx: Option<Signal<usize>>,
    min_scale: i64,
    on_hover: Callback<Option<usize>>,
    on_click: Option<Callback<usize>>,
) -> impl IntoView {
    let count = slots.len().max(1);
    let max_v = slots
        .iter()
        .map(|s| s.totals.max_val())
        .max()
        .unwrap_or(0)
        .max(min_scale);

    let plot_left = 58.0_f64;
    let plot_top = 20.0_f64;
    let plot_width = 882.0_f64;
    let plot_height = 195.0_f64;
    let base_y = plot_top + plot_height;
    let slot_w = plot_width / count as f64;

    let x_for = |idx: usize| -> f64 {
        if count == 1 {
            plot_left + plot_width / 2.0
        } else {
            plot_left + (idx as f64 + 0.5) * slot_w
        }
    };
    let y_for = |val: i64| -> f64 {
        let ratio = (val.max(0) as f64) / (max_v as f64);
        base_y - ratio * plot_height
    };

    let pts_in: Vec<(f64, f64)> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (x_for(i), y_for(s.totals.masuk)))
        .collect();
    let pts_out: Vec<(f64, f64)> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (x_for(i), y_for(s.totals.keluar)))
        .collect();
    let pts_loan: Vec<(f64, f64)> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (x_for(i), y_for(s.totals.pinjam)))
        .collect();

    let (line_in, area_in) = build_spline_paths(&pts_in, plot_top, base_y);
    let (line_out, area_out) = build_spline_paths(&pts_out, plot_top, base_y);
    let (line_loan, area_loan) = build_spline_paths(&pts_loan, plot_top, base_y);

    let grad_in_id = format!("{id_prefix}-grad-in");
    let grad_out_id = format!("{id_prefix}-grad-out");
    let grad_loan_id = format!("{id_prefix}-grad-loan");
    let grad_in_url = format!("url(#{grad_in_id})");
    let grad_out_url = format!("url(#{grad_out_id})");
    let grad_loan_url = format!("url(#{grad_loan_id})");

    let grid_lines = (0..=4)
        .map(|i| {
            let frac = i as f64 / 4.0;
            let y = plot_top + plot_height * (1.0 - frac);
            let val = (max_v as f64 * frac).round() as i64;
            view! {
                <g>
                    <line
                        x1=format!("{plot_left:.1}")
                        y1=format!("{y:.1}")
                        x2=format!("{:.1}", plot_left + plot_width)
                        y2=format!("{y:.1}")
                        stroke="rgba(148, 163, 184, 0.14)"
                        stroke-dasharray="4 4"
                    />
                    <text
                        x=format!("{:.1}", plot_left - 8.0)
                        y=format!("{:.1}", y + 4.0)
                        text-anchor="end"
                        fill="#94a3b8"
                        font-size="11"
                    >
                        {format_compact_rp(val)}
                    </text>
                </g>
            }
        })
        .collect_view();

    let point_markers = slots
        .iter()
        .enumerate()
        .map(|(idx, slot)| {
            let cx = x_for(idx);
            let cy_in = pts_in[idx].1;
            let cy_out = pts_out[idx].1;
            let cy_loan = pts_loan[idx].1;
            let x0 = plot_left + idx as f64 * slot_w;
            let label = slot.label.clone();
            let label_size = if count > 16 { "10.5" } else { "12" };

            let is_selected = move || selected_idx.map(|s| s.get() == idx).unwrap_or(false);
            let is_hovered = move || hovered_idx.get() == Some(idx);
            let is_active = move || is_hovered() || is_selected();

            let dot_r = move || {
                if is_active() {
                    "4.5"
                } else if count <= 14 {
                    "2.8"
                } else {
                    "0"
                }
            };
            let label_fill = move || if is_active() { "#93c5fd" } else { "#94a3b8" };
            let label_weight = move || if is_active() { "700" } else { "500" };
            let guide_opacity = move || if is_active() { "1" } else { "0" };
            let bg_highlight = move || {
                if is_selected() {
                    "rgba(59, 130, 246, 0.16)"
                } else if is_hovered() {
                    "rgba(59, 130, 246, 0.08)"
                } else {
                    "transparent"
                }
            };
            let bg_stroke = move || {
                if is_selected() {
                    "rgba(96, 165, 250, 0.48)"
                } else {
                    "transparent"
                }
            };

            view! {
                <g
                    class="svg-clickable"
                    on:mouseenter=move |_| on_hover.run(Some(idx))
                    on:mouseleave=move |_| on_hover.run(None)
                    on:click=move |_| {
                        if let Some(cb) = on_click {
                            cb.run(idx);
                        }
                    }
                >
                    <rect
                        x=format!("{x0:.1}")
                        y=format!("{:.1}", plot_top - 6.0)
                        width=format!("{slot_w:.1}")
                        height=format!("{:.1}", plot_height + 36.0)
                        rx="6"
                        fill=bg_highlight
                        stroke=bg_stroke
                    />
                    <line
                        x1=format!("{cx:.1}")
                        y1=format!("{plot_top:.1}")
                        x2=format!("{cx:.1}")
                        y2=format!("{base_y:.1}")
                        stroke="rgba(96, 165, 250, 0.48)"
                        stroke-width="1.5"
                        stroke-dasharray="3 3"
                        opacity=guide_opacity
                    />
                    <circle cx=format!("{cx:.1}") cy=format!("{cy_in:.1}") r=dot_r fill="#10b981" stroke="#020817" stroke-width="1.5" />
                    <circle cx=format!("{cx:.1}") cy=format!("{cy_out:.1}") r=dot_r fill="#ef4444" stroke="#020817" stroke-width="1.5" />
                    <circle cx=format!("{cx:.1}") cy=format!("{cy_loan:.1}") r=dot_r fill="#f59e0b" stroke="#020817" stroke-width="1.5" />
                    <text
                        x=format!("{cx:.1}")
                        y=format!("{:.1}", base_y + 20.0)
                        text-anchor="middle"
                        fill=label_fill
                        font-weight=label_weight
                        font-size=label_size
                    >
                        {label}
                    </text>
                </g>
            }
        })
        .collect_view();

    view! {
        <svg class="chart-svg" viewBox="0 0 960 258" preserveAspectRatio="xMidYMid meet">
            <defs>
                <linearGradient id=grad_in_id x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#10b981" stop-opacity="0.38" />
                    <stop offset="100%" stop-color="#10b981" stop-opacity="0.02" />
                </linearGradient>
                <linearGradient id=grad_out_id x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#ef4444" stop-opacity="0.34" />
                    <stop offset="100%" stop-color="#ef4444" stop-opacity="0.02" />
                </linearGradient>
                <linearGradient id=grad_loan_id x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#f59e0b" stop-opacity="0.32" />
                    <stop offset="100%" stop-color="#f59e0b" stop-opacity="0.02" />
                </linearGradient>
            </defs>

            {grid_lines}

            <line
                x1=format!("{plot_left:.1}")
                y1=format!("{base_y:.1}")
                x2=format!("{:.1}", plot_left + plot_width)
                y2=format!("{base_y:.1}")
                stroke="rgba(148, 163, 184, 0.28)"
            />

            <path d=area_in fill=grad_in_url />
            <path d=area_out fill=grad_out_url />
            <path d=area_loan fill=grad_loan_url />

            <path d=line_in fill="none" stroke="#10b981" stroke-width="2.6" stroke-linecap="round" />
            <path d=line_out fill="none" stroke="#ef4444" stroke-width="2.6" stroke-linecap="round" />
            <path d=line_loan fill="none" stroke="#f59e0b" stroke-width="2.6" stroke-linecap="round" />

            {point_markers}
        </svg>
    }
}

#[component]
pub fn AnnualChart(
    annual: Signal<Vec<BucketPoint>>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
) -> impl IntoView {
    let (hovered_idx, set_hovered_idx) = signal(Option::<usize>::None);
    let sel_idx_sig = Signal::derive(move || selected_month.get().saturating_sub(1) as usize);

    view! {
        <section class="chart-card glass-panel">
            <div class="chart-header">
                <div>
                    <h3 class="chart-title">
                        {move || format!("Grafik Tahunan {}", selected_year.get())}
                    </h3>
                    <p class="chart-subtitle">
                        "Ringkasan 12 bulan (arahkan kursor ke bulan untuk detail)"
                    </p>
                </div>
                {chart_legend()}
            </div>

            <div class="chart-readout">
                {move || {
                    let data = annual.get();
                    let idx = hovered_idx
                        .get()
                        .unwrap_or_else(|| sel_idx_sig.get())
                        .min(11);
                    let m = (idx + 1) as u32;
                    let b = data.get(idx).copied().unwrap_or_default();
                    view! {
                        <span class="readout-label">{format!("{} {}:", month_name(m), selected_year.get())}</span>
                        <span class="readout-val val-masuk">{format!("Masuk {}", format_rp(b.masuk))}</span>
                        <span class="readout-val val-keluar">{format!("Keluar {}", format_rp(b.keluar))}</span>
                        <span class="readout-val val-pinjam">{format!("Pinjam {}", format_rp(b.pinjam))}</span>
                    }
                }}
            </div>

            <div class="svg-scroll">
                {move || {
                    let data = annual.get();
                    let slots: Vec<ChartSlot> = (0..12)
                        .map(|idx| ChartSlot {
                            label: MONTH_SHORT[idx].to_string(),
                            totals: data.get(idx).copied().unwrap_or_default(),
                        })
                        .collect();

                    render_spline_svg(
                        "annual",
                        slots,
                        hovered_idx,
                        Some(sel_idx_sig),
                        1_000_000,
                        Callback::new(move |idx| set_hovered_idx.set(idx)),
                        None,
                    )
                }}
            </div>
        </section>
    }
}

#[component]
pub fn WeeklyChart(
    weekly: Signal<Vec<BucketPoint>>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
) -> impl IntoView {
    let (hovered_idx, set_hovered_idx) = signal(Option::<usize>::None);

    view! {
        <section class="chart-card glass-panel">
            <div class="chart-header">
                <div>
                    <h3 class="chart-title">
                        {move || format!("Grafik Mingguan — {} {}", month_name(selected_month.get()), selected_year.get())}
                    </h3>
                    <p class="chart-subtitle">
                        "Pengelompokan Minggu 1–5 (1-7, 8-14, 15-21, 22-28, 29-akhir bulan)"
                    </p>
                </div>
                {chart_legend()}
            </div>

            <div class="chart-readout">
                {move || {
                    let data = weekly.get();
                    let w = hovered_idx.get().unwrap_or(0).min(4);
                    let b = data.get(w).copied().unwrap_or_default();
                    let total_days = days_in_month(selected_year.get(), selected_month.get());
                    let start_d = w as u32 * 7 + 1;
                    let end_d = if w == 4 { total_days } else { ((w as u32 + 1) * 7).min(total_days) };
                    let range_label = if start_d <= total_days {
                        format!("Tgl {}-{}", start_d, end_d)
                    } else {
                        "Tidak ada tanggal".to_string()
                    };
                    view! {
                        <span class="readout-label">{format!("Minggu {} ({range_label}):", w + 1)}</span>
                        <span class="readout-val val-masuk">{format!("Masuk {}", format_rp(b.masuk))}</span>
                        <span class="readout-val val-keluar">{format!("Keluar {}", format_rp(b.keluar))}</span>
                        <span class="readout-val val-pinjam">{format!("Pinjam {}", format_rp(b.pinjam))}</span>
                    }
                }}
            </div>

            <div class="svg-scroll">
                {move || {
                    let data = weekly.get();
                    let total_days = days_in_month(selected_year.get(), selected_month.get());
                    let slots: Vec<ChartSlot> = (0..5)
                        .map(|idx| {
                            let start_d = idx as u32 * 7 + 1;
                            let end_d = if idx == 4 { total_days } else { ((idx as u32 + 1) * 7).min(total_days) };
                            let label = if start_d <= total_days {
                                format!("M{} ({}-{})", idx + 1, start_d, end_d)
                            } else {
                                format!("M{} (-)", idx + 1)
                            };
                            ChartSlot {
                                label,
                                totals: data.get(idx).copied().unwrap_or_default(),
                            }
                        })
                        .collect();

                    render_spline_svg(
                        "weekly",
                        slots,
                        hovered_idx,
                        None,
                        500_000,
                        Callback::new(move |idx| set_hovered_idx.set(idx)),
                        None,
                    )
                }}
            </div>
        </section>
    }
}

#[component]
pub fn DailyChart(
    daily: Signal<Vec<BucketPoint>>,
    selected_year: ReadSignal<i32>,
    selected_month: ReadSignal<u32>,
) -> impl IntoView {
    let (hovered_idx, set_hovered_idx) = signal(Option::<usize>::None);

    view! {
        <section class="chart-card glass-panel">
            <div class="chart-header">
                <div>
                    <h3 class="chart-title">
                        {move || format!("Grafik Harian — {} {}", month_name(selected_month.get()), selected_year.get())}
                    </h3>
                    <p class="chart-subtitle">
                        "Pergerakan uang masuk, keluar, dan pinjaman setiap tanggal pada bulan terpilih"
                    </p>
                </div>
                {chart_legend()}
            </div>

            <div class="chart-readout">
                {move || {
                    let data = daily.get();
                    let active_idx = hovered_idx.get().unwrap_or_else(|| {
                        data.iter()
                            .position(|b| b.max_val() > 0)
                            .unwrap_or(0)
                    });
                    let b = data.get(active_idx).copied().unwrap_or_default();
                    view! {
                        <span class="readout-label">{format!("Tgl {} {}:", active_idx + 1, month_name(selected_month.get()))}</span>
                        <span class="readout-val val-masuk">{format!("Masuk {}", format_rp(b.masuk))}</span>
                        <span class="readout-val val-keluar">{format!("Keluar {}", format_rp(b.keluar))}</span>
                        <span class="readout-val val-pinjam">{format!("Pinjam {}", format_rp(b.pinjam))}</span>
                    }
                }}
            </div>

            <div class="svg-scroll">
                {move || {
                    let data = daily.get();
                    let days = days_in_month(selected_year.get(), selected_month.get()) as usize;
                    let slots: Vec<ChartSlot> = (0..days)
                        .map(|idx| ChartSlot {
                            label: (idx + 1).to_string(),
                            totals: data.get(idx).copied().unwrap_or_default(),
                        })
                        .collect();

                    render_spline_svg(
                        "daily",
                        slots,
                        hovered_idx,
                        None,
                        200_000,
                        Callback::new(move |idx| set_hovered_idx.set(idx)),
                        None,
                    )
                }}
            </div>
        </section>
    }
}
