// Deve Sub — Dioxus Web frontend WASM entry point.
//
// CSR mode (ADR-0001): renders UI, collects intent, dispatches typed REST
// requests to `/api/v1/*`. No business logic in the frontend.
//
// This file is text-included into `main.rs` only under
// `target_family = "wasm"`. On native targets the bin target exits with a
// clear error instead — the frontend must be built separately via
// `dx build --release --package deve-sub-web` for `wasm32-unknown-unknown`
// and served from `apps/web/dist/`.

mod api;
mod app_shell;
mod i18n;
mod pages;
mod theme;

use app_shell::AppShell;
use dioxus::prelude::*;
use i18n::{Language, t};
use theme::Theme;

use pages::{
    audit::AuditPage, dashboard::DashboardPage, login::LoginPage, nodes::NodesPage,
    settings::SettingsPage, setup::SetupPage, sources::SourcesPage,
    subscriptions::SubscriptionsPage, templates::TemplatesPage, users::UsersPage,
};

/// Top-level view state driven by auth status.
#[derive(Clone, Copy, PartialEq)]
enum AuthState {
    /// Checking session on initial load.
    Checking,
    /// No admin exists yet — show setup wizard.
    NeedsSetup,
    /// Admin exists but not logged in — show login.
    Unauthenticated,
    /// Session active — show main app.
    Authenticated,
}

/// Navigation page within the authenticated app.
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Dashboard,
    Nodes,
    Sources,
    Templates,
    Subscriptions,
    Users,
    Audit,
    Settings,
}

fn app() -> Element {
    let mut auth_state = use_signal(|| AuthState::Checking);
    let mut lang = use_context_provider(|| Signal::new(theme::read_language()));
    let mut current_theme = use_context_provider(|| Signal::new(theme::read_theme()));
    let current_page = use_signal(|| Page::Dashboard);

    use_effect(move || {
        let language = match *lang.read() {
            Language::Zh => "zh-CN",
            Language::En => "en",
        };
        if let Some(html) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.document_element())
        {
            let _ = html.set_attribute("lang", language);
        }
    });

    // Check auth on mount.
    use_future(move || async move {
        match api::auth::me().await {
            Ok(_) => auth_state.set(AuthState::Authenticated),
            Err(e) if e.status == 401 => {
                // Distinguish "no admin yet" from "need login" via the
                // side-effect-free GET /auth/status endpoint (DS-AUD-002).
                match api::auth::status().await {
                    Ok(s) if s.initialized => auth_state.set(AuthState::Unauthenticated),
                    Ok(_) => auth_state.set(AuthState::NeedsSetup),
                    Err(_) => auth_state.set(AuthState::Unauthenticated),
                }
            }
            Err(_) => auth_state.set(AuthState::Unauthenticated),
        }
    });

    // Apply theme on mount and when it changes.
    use_future(move || async move {
        let th = *current_theme.read();
        theme::apply_theme(th);
        if theme::read_reduce_motion() {
            theme::apply_reduce_motion(true);
        }
        if let Some(accent) = theme::read_custom_accent() {
            theme::apply_custom_accent(&accent);
        }
    });

    let l = *lang.read();

    let view = match *auth_state.read() {
        AuthState::Checking => rsx! {
            div { class: "flex min-h-screen items-center justify-center bg-stone-50 dark:bg-stone-950",
                div { class: "flex flex-col items-center gap-3",
                    div { class: "h-8 w-8 animate-spin rounded-full border-2 border-stone-300 border-t-amber-600 dark:border-stone-700 dark:border-t-amber-500" }
                    p { class: "text-sm text-stone-500 dark:text-stone-400", {t(l, "common.loading")} }
                }
            }
        },
        AuthState::NeedsSetup => rsx! {
            SetupPage { lang: lang, on_done: move |_| {
                auth_state.set(AuthState::Unauthenticated);
            }}
        },
        AuthState::Unauthenticated => rsx! {
            LoginPage { lang: lang, on_success: move |_| {
                auth_state.set(AuthState::Authenticated);
            }}
        },
        AuthState::Authenticated => rsx! {
            AppShell {
                lang,
                page: current_page,
                on_logged_out: move |_| auth_state.set(AuthState::Unauthenticated),
                match *current_page.read() {
                    Page::Dashboard => rsx! { DashboardPage { lang: lang } },
                    Page::Nodes => rsx! { NodesPage { lang: lang } },
                    Page::Sources => rsx! { SourcesPage { lang: lang } },
                    Page::Templates => rsx! { TemplatesPage { lang: lang } },
                    Page::Subscriptions => rsx! { SubscriptionsPage { lang: lang } },
                    Page::Users => rsx! { UsersPage { lang: lang } },
                    Page::Audit => rsx! { AuditPage { lang: lang } },
                    Page::Settings => rsx! {
                        SettingsPage {
                            theme: current_theme,
                            lang: lang,
                            on_theme_change: move |th: Theme| {
                                theme::apply_theme(th);
                                current_theme.set(th);
                            },
                            on_lang_change: move |v: Language| {
                                theme::save_language(v);
                                lang.set(v);
                            },
                        }
                    },
                }
            }
        },
    };
    rsx! {
        // WHY: asset! registers the stylesheet with dx so production dist
        // includes the file; legacy resource links alone did not copy it.
        document::Stylesheet { href: asset!("/src/styles/tailwind.css") }
        {view}
    }
}

mod components {
    use super::*;

    #[derive(Props, Clone, PartialEq)]
    pub struct LanguageSwitcherProps {
        lang: Signal<Language>,
        on_change: EventHandler<Language>,
    }

    /// Language switcher (Zh/En) with persistence.
    #[component]
    pub fn LanguageSwitcher(props: LanguageSwitcherProps) -> Element {
        let l = *props.lang.read();
        rsx! {
            div { class: "flex items-center gap-1",
                button {
                    class: if l == Language::Zh {
                        "rounded-md px-2 py-1 text-xs font-medium text-amber-700 bg-amber-50 dark:text-amber-400 dark:bg-amber-900/20"
                    } else {
                        "rounded-md px-2 py-1 text-xs font-medium text-stone-500 hover:bg-stone-100 dark:text-stone-400 dark:hover:bg-stone-800"
                    },
                    onclick: move |_| props.on_change.call(Language::Zh),
                    "中文"
                }
                button {
                    class: if l == Language::En {
                        "rounded-md px-2 py-1 text-xs font-medium text-amber-700 bg-amber-50 dark:text-amber-400 dark:bg-amber-900/20"
                    } else {
                        "rounded-md px-2 py-1 text-xs font-medium text-stone-500 hover:bg-stone-100 dark:text-stone-400 dark:hover:bg-stone-800"
                    },
                    onclick: move |_| props.on_change.call(Language::En),
                    "EN"
                }
            }
        }
    }
}

fn main() {
    dioxus::launch(app);
}
