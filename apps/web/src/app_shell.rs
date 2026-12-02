//! Authenticated navigation and its browser-owned focus lifecycle.

use std::rc::Rc;

use dioxus::prelude::*;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Document, Element as DomElement, Event, FocusOptions, HtmlElement, MediaQueryList};

use super::{Page, components::LanguageSwitcher};
use crate::{
    api,
    i18n::{Language, t},
    theme,
};

const NAV_ITEMS: [(Page, &str); 8] = [
    (Page::Dashboard, "nav.dashboard"),
    (Page::Nodes, "nav.nodes"),
    (Page::Sources, "nav.sources"),
    (Page::Templates, "nav.templates"),
    (Page::Subscriptions, "nav.subscriptions"),
    (Page::Users, "nav.users"),
    (Page::Audit, "nav.audit"),
    (Page::Settings, "nav.settings"),
];

// Keep the focus transition on the same edge as Tailwind's md layout.
const DESKTOP_QUERY: &str = "(min-width: 48rem)";
const NAVIGATION_ID: &str = "app-navigation";
const MENU_ID: &str = "app-menu-toggle";
const WORKSPACE_ID: &str = "app-workspace";
const CURRENT_ITEM: &str = "nav button[aria-current='page']";

#[derive(Clone, Copy)]
enum FocusTarget {
    DrawerItem,
    Desktop,
    Menu,
}

#[derive(Clone, Copy, PartialEq)]
enum LogoutState {
    Idle,
    Pending,
    Failed,
}

struct ViewportListener {
    query: MediaQueryList,
    change: Closure<dyn FnMut(Event)>,
}

impl Drop for ViewportListener {
    fn drop(&mut self) {
        let _ = self
            .query
            .remove_event_listener_with_callback("change", self.change.as_ref().unchecked_ref());
    }
}

fn document() -> Option<Document> {
    web_sys::window()?.document()
}

fn apply_focus(target: FocusTarget) -> Option<()> {
    let document = document()?;
    let element = match target {
        FocusTarget::DrawerItem => document
            .get_element_by_id(NAVIGATION_ID)?
            .query_selector(CURRENT_ITEM)
            .ok()??,
        FocusTarget::Desktop => {
            let sidebar = document.get_element_by_id(NAVIGATION_ID)?;
            let height = f64::from(document.document_element()?.client_height());
            let visible = |element: &DomElement| {
                let rect = element.get_bounding_client_rect();
                rect.height() > 0.0 && rect.top() >= 0.0 && rect.bottom() <= height
            };
            if document.active_element().is_some_and(|active| {
                sidebar.contains(Some(&active))
                    && !sidebar.is_same_node(Some(&active))
                    && visible(&active)
            }) {
                return Some(());
            }
            // The desktop sidebar scrolls with the document. When its controls
            // are above the viewport, focus the workspace at the current offset.
            sidebar
                .query_selector(CURRENT_ITEM)
                .ok()
                .flatten()
                .filter(visible)
                .or_else(|| document.get_element_by_id(WORKSPACE_ID))?
        }
        FocusTarget::Menu => document.get_element_by_id(MENU_ID)?,
    };
    let element = element.dyn_into::<HtmlElement>().ok()?;
    let options = FocusOptions::new();
    // Only the mobile drawer can reveal an item by scrolling independently.
    options.set_prevent_scroll(!matches!(target, FocusTarget::DrawerItem));
    element.focus_with_options(&options).ok()
}

fn reveal_focused_nav_item() -> Option<()> {
    let document = document()?;
    let nav = document
        .get_element_by_id(NAVIGATION_ID)?
        .query_selector("nav")
        .ok()??;
    let active = document.active_element()?;
    if nav.contains(Some(&active)) {
        let clipped =
            active.get_bounding_client_rect().bottom() - nav.get_bounding_client_rect().bottom();
        if clipped > 0.0 {
            // An alert in the footer can shorten the navigation scrollport.
            nav.scroll_by_with_x_and_y(0.0, clipped.ceil());
        }
    }
    Some(())
}

fn wrap_tab(event: &KeyboardEvent) -> Option<()> {
    if event
        .modifiers()
        .intersects(Modifiers::ALT | Modifiers::CONTROL | Modifiers::META)
    {
        return None;
    }
    let document = document()?;
    let sidebar = document.get_element_by_id(NAVIGATION_ID)?;
    let buttons = sidebar.query_selector_all("button:enabled").ok()?;
    let first = buttons.item(0)?;
    let last = buttons.item(buttons.length().checked_sub(1)?)?;
    let active = document.active_element()?;
    let at_drawer = sidebar.is_same_node(Some(&active));
    let target = if event.modifiers().contains(Modifiers::SHIFT) {
        (at_drawer || first.is_same_node(Some(&active))).then_some(last)?
    } else {
        (at_drawer || last.is_same_node(Some(&active))).then_some(first)?
    };
    // Chromium can leave a modal for browser chrome at the tab boundary.
    event.prevent_default();
    target.dyn_into::<HtmlElement>().ok()?.focus().ok()
}

#[component]
pub(super) fn AppShell(
    mut lang: Signal<Language>,
    mut page: Signal<Page>,
    on_logged_out: EventHandler<()>,
    children: Element,
) -> Element {
    let viewport = use_hook(|| web_sys::window()?.match_media(DESKTOP_QUERY).ok().flatten());
    let mut desktop = use_signal(|| viewport.as_ref().is_some_and(MediaQueryList::matches));
    let mut open = use_signal(|| false);
    let mut logout = use_signal(|| LogoutState::Idle);
    let mut next_focus = use_signal(|| None::<FocusTarget>);

    use_hook(move || {
        let query = viewport?;
        let watched = query.clone();
        let change = Closure::<dyn FnMut(Event)>::new(move |_| {
            let wide = watched.matches();
            // Read focus while both the old sidebar and menu still have their
            // previous visibility. Changing layout must not replace the nav DOM.
            let target = document().and_then(|document| {
                let active = document.active_element()?;
                let in_sidebar = document
                    .get_element_by_id(NAVIGATION_ID)?
                    .contains(Some(&active));
                if wide && (active.id() == MENU_ID || in_sidebar) {
                    Some(FocusTarget::Desktop)
                } else if !wide && in_sidebar {
                    Some(FocusTarget::Menu)
                } else {
                    None
                }
            });
            next_focus.set(target);
            open.set(false);
            desktop.set(wide);
        });
        query
            .add_event_listener_with_callback("change", change.as_ref().unchecked_ref())
            .ok()?;
        Some(Rc::new(ViewportListener { query, change }))
    });

    use_effect(move || {
        let requested = *next_focus.read();
        if let Some(target) = requested {
            // Wait for the destination to be visible and for inert to be removed.
            let _ = apply_focus(target);
            next_focus.set(None);
        }
        if *logout.read() == LogoutState::Failed && *open.read() && !*desktop.read() {
            let _ = reveal_focused_nav_item();
        }
    });

    let narrow = !*desktop.read();
    let drawer = narrow && *open.read();
    let visibility = if drawer {
        "flex app-navigation-drawer"
    } else if narrow {
        "hidden md:flex"
    } else {
        "flex"
    };
    let l = *lang.read();
    let logout_state = *logout.read();
    let logout_error = (logout_state == LogoutState::Failed).then(|| t(l, "auth.logout_failed"));
    let mut dismiss = move || {
        open.set(false);
        next_focus.set(Some(FocusTarget::Menu));
    };

    rsx! {
        div { class: "flex min-h-screen bg-stone-50 text-stone-900 dark:bg-stone-950 dark:text-stone-100",
            if drawer {
                div {
                    class: "fixed inset-0 z-30 bg-black/30 md:hidden",
                    aria_hidden: "true",
                    onclick: move |_| dismiss(),
                }
            }

            aside {
                id: NAVIGATION_ID,
                class: "app-navigation {visibility} w-56 shrink-0 flex-col border-r border-stone-200 bg-white dark:border-stone-800 dark:bg-stone-900",
                role: drawer.then_some("dialog"),
                aria_modal: drawer.then_some("true"),
                aria_labelledby: drawer.then_some("app-navigation-title"),
                // Pointer clicks on the drawer's blank areas must keep its key handler reachable.
                tabindex: drawer.then_some("-1"),
                onkeydown: move |event| {
                    if !drawer { return; }
                    match event.key() {
                        Key::Escape => {
                            event.prevent_default();
                            dismiss();
                        }
                        Key::Tab => { let _ = wrap_tab(&event); }
                        _ => {}
                    }
                },
                div { class: "flex h-16 shrink-0 items-center px-6",
                    span { id: "app-navigation-title", class: "text-lg font-bold text-amber-600 dark:text-amber-500", "Deve Sub" }
                }
                nav { class: "flex-1 space-y-1 p-4",
                    for (target, label_key) in NAV_ITEMS {
                        {
                            let current = *page.read() == target;
                            let class = if current {
                                "flex w-full items-center gap-3 rounded-md bg-amber-50 px-3 py-2 text-sm font-medium text-amber-700 dark:bg-amber-900/20 dark:text-amber-400"
                            } else {
                                "flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm font-medium text-stone-600 hover:bg-stone-100 dark:text-stone-300 dark:hover:bg-stone-800"
                            };
                            rsx! {
                                button {
                                    key: "{label_key}",
                                    class: "{class}",
                                    aria_current: current.then_some("page"),
                                    onclick: move |_| {
                                        page.set(target);
                                        if drawer { dismiss(); }
                                    },
                                    {t(l, label_key)}
                                }
                            }
                        }
                    }
                }
                footer { class: "shrink-0 border-t border-stone-200 p-4 dark:border-stone-800",
                    if let Some(message) = logout_error.filter(|_| drawer) {
                        p { class: "ui-error mb-2 text-sm", role: "alert", "{message}" }
                    }
                    button {
                        class: "flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm font-medium text-stone-600 hover:bg-stone-100 disabled:opacity-50 dark:text-stone-300 dark:hover:bg-stone-800",
                        disabled: logout_state == LogoutState::Pending,
                        onclick: move |_| {
                            if *logout.peek() == LogoutState::Pending { return; }
                            logout.set(LogoutState::Pending);
                            if drawer { dismiss(); }
                            spawn(async move {
                                match api::auth::logout().await {
                                    Ok(()) => on_logged_out.call(()),
                                    Err(error) if error.status == 401 => on_logged_out.call(()),
                                    Err(_) => logout.set(LogoutState::Failed),
                                }
                            });
                        },
                        {t(l, "auth.logout")}
                    }
                }
            }

            div {
                class: "flex min-w-0 flex-1 flex-col",
                "inert": drawer.then_some(""),
                header {
                    class: "sticky top-0 z-20 flex h-16 items-center justify-between border-b border-stone-200 bg-white px-4 md:static md:z-auto dark:border-stone-800 dark:bg-stone-900",
                    if narrow {
                        button {
                            id: MENU_ID,
                            class: "flex size-11 shrink-0 items-center justify-center rounded-md text-stone-500 hover:bg-stone-100 dark:text-stone-400 dark:hover:bg-stone-800",
                            aria_label: t(l, "nav.menu"),
                            aria_expanded: drawer,
                            aria_controls: NAVIGATION_ID,
                            onclick: move |_| {
                                open.set(true);
                                next_focus.set(Some(FocusTarget::DrawerItem));
                            },
                            "☰"
                        }
                    }
                    h1 { class: "text-sm font-semibold text-stone-400 dark:text-stone-500", {t(l, "app.title")} }
                    LanguageSwitcher {
                        lang,
                        on_change: move |value: Language| {
                            theme::save_language(value);
                            lang.set(value);
                        },
                    }
                }
                main { id: WORKSPACE_ID, tabindex: "-1", class: "flex-1 overflow-y-auto p-6", {children} }
                if let Some(message) = logout_error.filter(|_| !drawer) {
                    p {
                        class: "ui-error pointer-events-none fixed inset-x-4 bottom-4 z-20 text-sm md:left-auto md:w-80",
                        role: "alert",
                        "{message}"
                    }
                }
            }
        }
    }
}
