mod api;
mod charts;
mod dashboard;
mod models;

use api::{api_get, api_post, clear_token, get_token, set_token};
use dashboard::MoneyNotesApp;
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use models::SessionUser;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize)]
struct AuthReq {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginResp {
    token: String,
    user: SessionUser,
}

#[derive(Deserialize)]
struct LogoutResp {
    #[allow(dead_code)]
    ok: bool,
}

fn main() {
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let (current_user, set_current_user) = signal(Option::<SessionUser>::None);
    let is_logged_in = Memo::new(move |_| current_user.get().is_some());
    let (checking_session, set_checking_session) = signal(get_token().is_some());

    let (is_login, set_is_login) = signal(true);
    let (is_switching, set_is_switching) = signal(false);

    let (signup_clicked, set_signup_clicked) = signal(false);
    let (login_clicked, set_login_clicked) = signal(false);

    let (su_username, set_su_username) = signal(String::new());
    let (su_password, set_su_password) = signal(String::new());

    let (li_username, set_li_username) = signal(String::new());
    let (li_password, set_li_password) = signal(String::new());

    let (toast, set_toast) = signal(Option::<String>::None);

    Effect::new(move |_| {
        if get_token().is_some() {
            spawn_local(async move {
                match api_get::<SessionUser>("/api/me").await {
                    Ok(user) => set_current_user.set(Some(user)),
                    Err(_) => clear_token(),
                }
                set_checking_session.set(false);
            });
        }
    });

    let toggle_mode = move |target_login: bool| {
        if is_login.get() == target_login {
            return;
        }
        set_is_switching.set(true);
        set_is_login.set(target_login);

        set_timeout(
            move || set_is_switching.set(false),
            Duration::from_millis(420),
        );
    };

    let show_toast = move |msg: String| {
        set_toast.set(Some(msg));
        set_timeout(move || set_toast.set(None), Duration::from_millis(2800));
    };

    let on_signup_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        set_signup_clicked.set(true);
        set_timeout(
            move || set_signup_clicked.set(false),
            Duration::from_millis(380),
        );

        let user = su_username.get().trim().to_string();
        let pass = su_password.get();
        if user.is_empty() || pass.is_empty() {
            show_toast("Username dan password wajib diisi.".to_string());
            return;
        }

        spawn_local(async move {
            let req = AuthReq {
                username: user.clone(),
                password: pass,
            };
            match api_post::<_, SessionUser>("/api/register", &req).await {
                Ok(created) => {
                    set_su_username.set(String::new());
                    set_su_password.set(String::new());
                    set_li_username.set(created.username.clone());
                    set_li_password.set(String::new());
                    toggle_mode(true);
                    show_toast(format!("Akun '{}' terdaftar di database! Silakan login.", created.username));
                }
                Err(msg) => show_toast(msg),
            }
        });
    };

    let on_login_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        set_login_clicked.set(true);
        set_timeout(
            move || set_login_clicked.set(false),
            Duration::from_millis(380),
        );

        let user = li_username.get().trim().to_string();
        let pass = li_password.get();
        if user.is_empty() || pass.is_empty() {
            show_toast("Username dan password wajib diisi.".to_string());
            return;
        }

        spawn_local(async move {
            let req = AuthReq {
                username: user,
                password: pass,
            };
            match api_post::<_, LoginResp>("/api/login", &req).await {
                Ok(resp) => {
                    set_token(&resp.token);
                    set_li_password.set(String::new());
                    set_current_user.set(Some(resp.user));
                }
                Err(msg) => show_toast(msg),
            }
        });
    };

    let on_logout = Callback::new(move |_| {
        spawn_local(async move {
            let _ = api_post::<_, LogoutResp>("/api/logout", &serde_json::json!({})).await;
            clear_token();
            set_current_user.set(None);
            set_is_login.set(true);
            show_toast("Anda telah keluar dari MoneyNotes.".to_string());
        });
    });

    view! {
        {move || {
            if checking_session.get() {
                return view! {
                    <div class="page-wrapper">
                        <CircuitBackground />
                        <div class="glass-panel" style="padding: 24px 32px; z-index: 2;">
                            "Memeriksa sesi PostgreSQL..."
                        </div>
                    </div>
                }.into_any();
            }

            if is_logged_in.get() {
                let Some(initial_user) = current_user.get_untracked() else {
                    return view! { <div></div> }.into_any();
                };
                let (user_read, set_user_read) = signal(initial_user);
                Effect::new(move |_| {
                    if let Some(u) = current_user.get() {
                        set_user_read.set(u);
                    }
                });

                view! {
                    <div class="dashboard-bg">
                        <CircuitBackground />
                        <MoneyNotesApp
                            current_user=user_read
                            set_current_user=set_current_user
                            on_logout=on_logout
                        />
                    </div>
                }.into_any()
            } else {
                view! {
                    <div class="page-wrapper">
                        <CircuitBackground />

                        <div
                            class="auth-card"
                            class:login-mode=move || is_login.get()
                            class:is-switching=move || is_switching.get()
                        >
                            <div class="form-panel login-panel">
                                <h2 class="form-title">"Login"</h2>
                                <form class="auth-form" on:submit=on_login_submit>
                                    <div class="input-group">
                                        <span class="input-icon"><UserIcon /></span>
                                        <input
                                            type="text"
                                            placeholder="Username"
                                            prop:value=move || li_username.get()
                                            on:input=move |ev| set_li_username.set(event_target_value(&ev))
                                        />
                                    </div>

                                    <div class="input-group">
                                        <span class="input-icon"><LockIcon /></span>
                                        <input
                                            type="password"
                                            placeholder="Password"
                                            prop:value=move || li_password.get()
                                            on:input=move |ev| set_li_password.set(event_target_value(&ev))
                                        />
                                    </div>

                                    <button
                                        type="submit"
                                        class="submit-btn"
                                        class:clicked=move || login_clicked.get()
                                    >
                                        <span>"Login"</span>
                                    </button>
                                </form>

                                <div class="form-footer">
                                    <p>
                                        "Don't have an account? "
                                        <button
                                            type="button"
                                            class="switch-link"
                                            on:click=move |_| toggle_mode(false)
                                        >
                                            "Sign Up"
                                        </button>
                                    </p>
                                    <button
                                        type="button"
                                        class="forgot-link"
                                        on:click=move |_| show_toast("Silakan hubungi admin untuk reset password akun Anda.".to_string())
                                    >
                                        "Forgot Password?"
                                    </button>
                                </div>
                            </div>

                            <div class="form-panel signup-panel">
                                <h2 class="form-title">"Sign Up"</h2>
                                <form class="auth-form" on:submit=on_signup_submit>
                                    <div class="input-group">
                                        <span class="input-icon"><UserIcon /></span>
                                        <input
                                            type="text"
                                            placeholder="Username"
                                            prop:value=move || su_username.get()
                                            on:input=move |ev| set_su_username.set(event_target_value(&ev))
                                        />
                                    </div>

                                    <div class="input-group">
                                        <span class="input-icon"><LockIcon /></span>
                                        <input
                                            type="password"
                                            placeholder="Password"
                                            prop:value=move || su_password.get()
                                            on:input=move |ev| set_su_password.set(event_target_value(&ev))
                                        />
                                    </div>

                                    <button
                                        type="submit"
                                        class="submit-btn"
                                        class:clicked=move || signup_clicked.get()
                                    >
                                        <span>"Sign Up"</span>
                                    </button>
                                </form>

                                <div class="form-footer">
                                    <p>
                                        "Already have an account? "
                                        <button
                                            type="button"
                                            class="switch-link"
                                            on:click=move |_| toggle_mode(true)
                                        >
                                            "Login"
                                        </button>
                                    </p>
                                </div>
                            </div>

                            <div class="overlay-container">
                                <div class="overlay-content overlay-hello">
                                    <h1>"HELLO, FRIEND!"</h1>
                                    <p>"Daftar akun baru ke database MoneyNotes."</p>
                                </div>

                                <div class="overlay-content overlay-welcome">
                                    <h1>"MONEY"<br />"NOTES"</h1>
                                    <p>"Login untuk mengakses data keuangan Anda dari PostgreSQL."</p>
                                </div>
                            </div>
                        </div>

                        {move || toast.get().map(|msg| view! {
                            <div class="toast-banner">{msg}</div>
                        })}
                    </div>
                }.into_any()
            }
        }}
    }
}

#[component]
fn UserIcon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2" />
            <circle cx="12" cy="7" r="4" />
        </svg>
    }
}

#[component]
fn LockIcon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
            <path d="M7 11V7a5 5 0 0 1 10 0v4" />
        </svg>
    }
}

#[component]
fn CircuitBackground() -> impl IntoView {
    view! {
        <svg class="circuit-bg" viewBox="0 0 1440 900" preserveAspectRatio="xMidYMid slice">
            <defs>
                <filter id="blueGlow" x="-40%" y="-40%" width="180%" height="180%">
                    <feGaussianBlur stdDeviation="4" result="blur" />
                    <feMerge>
                        <feMergeNode in="blur" />
                        <feMergeNode in="SourceGraphic" />
                    </feMerge>
                </filter>
            </defs>

            <g stroke="#2563eb" stroke-width="1.5" fill="none" opacity="0.5">
                <path d="M 0 180 H 190 V 320 H 380" />
                <path d="M 60 0 V 260 H 250 V 450 H 0" />
                <path d="M 0 640 H 210 V 520 H 410" />
                <path d="M 140 900 V 710 H 320 V 590" />
            </g>

            <g stroke="#2563eb" stroke-width="1.5" fill="none" opacity="0.5">
                <path d="M 1440 210 H 1220 V 350 H 1040" />
                <path d="M 1340 0 V 290 H 1160 V 480 H 1440" />
                <path d="M 1440 620 H 1240 V 500 H 1030" />
                <path d="M 1290 900 V 720 H 1110 V 580" />
            </g>

            <g fill="#60a5fa" filter="url(#blueGlow)">
                <circle cx="190" cy="180" r="4" class="node-pulse" />
                <circle cx="60" cy="260" r="3.5" class="node-pulse delay-1" />
                <circle cx="210" cy="640" r="4.5" class="node-pulse delay-2" />
                <circle cx="140" cy="710" r="3.5" class="node-pulse" />
                <circle cx="1220" cy="210" r="4" class="node-pulse delay-1" />
                <circle cx="1340" cy="290" r="4.5" class="node-pulse delay-2" />
                <circle cx="1240" cy="620" r="4" class="node-pulse" />
                <circle cx="1290" cy="720" r="3.5" class="node-pulse delay-1" />
            </g>
        </svg>
    }
}
