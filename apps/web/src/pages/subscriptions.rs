//! Subscriptions page — list, create, edit, delete, token rotation, short
//! code, temp links (UI-009).

#![cfg(target_family = "wasm")]

use dioxus::prelude::*;
use wasm_bindgen::JsCast;

use crate::i18n::{Language, t};
use crate::pages::subscription_list::{self, ListStatus, use_subscription_list};
use crate::pages::subscription_modals::SubscriptionModals;
use crate::pages::subscription_row::SubscriptionRow;
use crate::pages::subscription_types::{
    CreateSubscriptionRequest, CreateTempLinkRequest, CreateTempLinkResponse,
    GetSubscriptionResponse, Modal, RotateTokenRequest, ShortCodeResponse, SubscriptionDto,
    SubscriptionResponse, TokenRotationResponse, UpdateSubscriptionRequest,
};
use crate::pages::util::copy_to_clipboard;

#[derive(Props, Clone, PartialEq)]
pub struct SubscriptionsProps {
    lang: Signal<Language>,
}

pub fn SubscriptionsPage(props: SubscriptionsProps) -> Element {
    let l = *props.lang.read();
    let list = use_subscription_list();
    let mut results_element = use_signal(|| None::<web_sys::HtmlElement>);
    let mut restore_results_focus = use_signal(|| false);
    use_effect(move || {
        if !restore_results_focus() {
            return;
        }
        restore_results_focus.set(false);
        // The dialog's opener may disappear in the same DOM update. Only
        // recover focus when the browser has no remaining focused control.
        if let Some(region) = results_element.peek().as_ref()
            && let Some(document) = region.owner_document()
            && document.active_element().is_none_or(|active| {
                document
                    .body()
                    .is_some_and(|body| active.is_same_node(Some(&body)))
            })
        {
            let _ = region.focus();
        }
    });
    let mut copied_id = use_signal(|| String::new());
    let mut action_error = use_signal(String::new);
    let mut modal = use_signal(|| Modal::None);
    let mut form_error = use_signal(|| String::new());
    let mut saving = use_signal(|| false);
    let mut info_msg = use_signal(|| String::new());

    let mut f_name = use_signal(String::new);
    let mut f_slug = use_signal(String::new);
    let mut f_template = use_signal(String::new);
    let mut f_profile = use_signal(|| "mihomo".to_string());
    let mut f_traffic = use_signal(String::new);
    let mut f_expires = use_signal(|| Option::<String>::None);
    let mut f_enabled = use_signal(|| true);
    let mut f_node_sel = use_signal(|| serde_json::json!({"mode": "dynamic"}));
    let mut f_temp_expiry = use_signal(String::new);

    let mut refresh_after_close = move || {
        modal.set(Modal::None);
        restore_results_focus.set(true);
        subscription_list::refresh(list);
    };

    let mut copy_link = move |id: String| {
        action_error.set(String::new());
        copied_id.set(String::new());
        spawn(async move {
            let path = format!("/subscriptions/{id}");
            match crate::api::get::<GetSubscriptionResponse>(&path).await {
                Ok(resp) => match resp.subscription.short_code {
                    Some(code) => {
                        let link = crate::pages::subscription_types::delivery_url(
                            "s",
                            &code,
                            &resp.subscription.profile,
                        );
                        match copy_to_clipboard(&link).await {
                            Ok(()) => copied_id.set(id),
                            Err(_) => action_error.set(t(l, "subs.copy_failed").to_string()),
                        }
                    }
                    None => action_error.set(t(l, "subs.generate_code_first").to_string()),
                },
                Err(e) => action_error.set(e.message),
            }
        });
    };

    let open_create = move |_| {
        if *saving.read() {
            return;
        }
        f_name.set(String::new());
        f_slug.set(String::new());
        f_template.set(String::new());
        f_profile.set("mihomo".to_string());
        f_traffic.set(String::new());
        f_expires.set(None);
        f_enabled.set(true);
        f_node_sel.set(serde_json::json!({"mode": "dynamic"}));
        form_error.set(String::new());
        modal.set(Modal::Create);
    };

    let mut open_edit = move |s: SubscriptionDto| {
        if *saving.read() {
            return;
        }
        f_name.set(s.name.clone());
        f_slug.set(s.slug.clone());
        f_profile.set(s.profile.clone());
        f_traffic.set(
            s.traffic_limit
                .map(|limit| limit.to_string())
                .unwrap_or_default(),
        );
        f_expires.set(s.expires_at.clone());
        f_enabled.set(s.enabled);
        f_node_sel.set(s.node_selection.clone());
        form_error.set(String::new());
        modal.set(Modal::Edit(s));
    };

    let mut open_delete = move |s: SubscriptionDto| {
        if *saving.read() {
            return;
        }
        form_error.set(String::new());
        modal.set(Modal::Delete(s));
    };

    let mut open_temp_link = move |s: SubscriptionDto| {
        if *saving.read() {
            return;
        }
        f_temp_expiry.set(String::new());
        form_error.set(String::new());
        modal.set(Modal::TempLink(s));
    };

    let close_modal = move |_| {
        if *saving.read() {
            return;
        }
        modal.set(Modal::None);
    };

    let mut do_rotate = move |sub: SubscriptionDto| {
        if *saving.read() {
            return;
        }
        form_error.set(String::new());
        modal.set(Modal::Rotate(sub));
    };

    let mut open_regenerate = move |sub: SubscriptionDto| {
        if *saving.read() {
            return;
        }
        form_error.set(String::new());
        modal.set(Modal::Regenerate(sub));
    };

    let do_submit = move |_| {
        if *saving.read() {
            return;
        }
        let state = (*modal.read()).clone();
        let traffic_limit = if matches!(state, Modal::Create | Modal::Edit(_)) {
            match crate::pages::subscription_types::parse_traffic_limit(&f_traffic.read()) {
                Ok(value) => value,
                Err(_) => {
                    form_error.set(t(l, "subs.invalid_traffic_limit").to_string());
                    return;
                }
            }
        } else {
            None
        };
        form_error.set(String::new());
        match state {
            Modal::Create => {
                let name = f_name.read().clone();
                let slug = f_slug.read().clone();
                let template_id = f_template.read().clone();
                if name.is_empty() || slug.is_empty() || template_id.is_empty() {
                    form_error.set(t(l, "subs.required_create").to_string());
                    return;
                }
                let req = CreateSubscriptionRequest {
                    name,
                    slug,
                    template_id,
                    profile: f_profile.read().clone(),
                    node_selection: f_node_sel.read().clone(),
                    traffic_limit,
                    expires_at: f_expires.read().clone(),
                };
                saving.set(true);
                spawn(async move {
                    match crate::api::send::<SubscriptionResponse, CreateSubscriptionRequest>(
                        "POST",
                        "/subscriptions",
                        Some(&req),
                    )
                    .await
                    {
                        Ok(resp) => {
                            modal.set(Modal::TokenDisplay(
                                crate::pages::subscription_types::delivery_url(
                                    "sub",
                                    &resp.token_plaintext,
                                    &resp.subscription.profile,
                                ),
                            ));
                            subscription_list::refresh(list);
                        }
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::Edit(s) => {
                let id = s.id.clone();
                let name = f_name.read().clone();
                let slug = f_slug.read().clone();
                if name.is_empty() || slug.is_empty() {
                    form_error.set(t(l, "subs.required_edit").to_string());
                    return;
                }
                let req = UpdateSubscriptionRequest {
                    name,
                    slug,
                    template_version_pin: s.template_version_pin,
                    profile: f_profile.read().clone(),
                    node_selection: f_node_sel.read().clone(),
                    traffic_limit,
                    expires_at: f_expires.read().clone(),
                    enabled: Some(*f_enabled.read()),
                };
                saving.set(true);
                spawn(async move {
                    let path = format!("/subscriptions/{id}");
                    match crate::api::send::<GetSubscriptionResponse, UpdateSubscriptionRequest>(
                        "PUT",
                        &path,
                        Some(&req),
                    )
                    .await
                    {
                        Ok(_) => refresh_after_close(),
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::Rotate(s) => {
                saving.set(true);
                spawn(async move {
                    let path = format!("/subscriptions/{}/rotate-token", s.id);
                    match crate::api::send::<TokenRotationResponse, RotateTokenRequest>(
                        "POST",
                        &path,
                        Some(&RotateTokenRequest {
                            grace_seconds: Some(0),
                        }),
                    )
                    .await
                    {
                        Ok(resp) => modal.set(Modal::TokenDisplay(
                            crate::pages::subscription_types::delivery_url(
                                "sub",
                                &resp.token_plaintext,
                                &s.profile,
                            ),
                        )),
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::Regenerate(s) => {
                saving.set(true);
                spawn(async move {
                    let path = format!("/subscriptions/{}/regenerate-short-code", s.id);
                    match crate::api::send::<ShortCodeResponse, serde_json::Value>(
                        "POST", &path, None,
                    )
                    .await
                    {
                        Ok(_) => {
                            action_error.set(String::new());
                            info_msg.set(t(l, "subs.regenerated").to_string());
                            refresh_after_close();
                        }
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::Delete(s) => {
                let id = s.id.clone();
                saving.set(true);
                spawn(async move {
                    let path = format!("/subscriptions/{id}");
                    match crate::api::delete(&path).await {
                        Ok(_) => refresh_after_close(),
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::TempLink(s) => {
                let id = s.id.clone();
                let expiry = f_temp_expiry.read().clone();
                if expiry.is_empty() {
                    form_error.set(t(l, "subs.required_expiry").to_string());
                    return;
                }
                let req = CreateTempLinkRequest { expires_at: expiry };
                saving.set(true);
                spawn(async move {
                    let path = format!("/subscriptions/{id}/temp-links");
                    match crate::api::send::<CreateTempLinkResponse, CreateTempLinkRequest>(
                        "POST",
                        &path,
                        Some(&req),
                    )
                    .await
                    {
                        Ok(resp) => modal.set(Modal::TokenDisplay(
                            crate::pages::subscription_types::delivery_url(
                                "sub",
                                &resp.token_plaintext,
                                &s.profile,
                            ),
                        )),
                        Err(e) => form_error.set(e.message),
                    }
                    saving.set(false);
                });
            }
            Modal::None | Modal::TokenDisplay(_) => {}
        }
    };

    let list_state = list.read();
    rsx! {
        div { class: "space-y-4",
            div { class: "flex items-center justify-between",
                h2 { id: "subscriptions-heading", class: "text-lg font-semibold text-stone-900 dark:text-stone-100", {t(l, "nav.subscriptions")} }
                button {
                    class: "ui-button ui-button-accent",
                    onclick: open_create,
                    {t(l, "subs.add")}
                }
            }

            if !action_error.read().is_empty() {
                div { class: "ui-error text-sm", role: "alert", "{action_error}" }
            }
            if !info_msg.read().is_empty() {
                div { class: "ui-success text-sm", role: "status", "{info_msg}" }
            }

            section {
                class: "space-y-4", aria_labelledby: "subscriptions-heading", tabindex: "-1",
                onmounted: move |event| {
                    if let Some(element) = event.data().downcast::<web_sys::Element>()
                        && let Ok(element) = element.clone().dyn_into::<web_sys::HtmlElement>()
                    {
                        results_element.set(Some(element));
                    }
                },
                if matches!(list_state.status(), ListStatus::Loading) {
                    div { class: "flex items-center justify-center py-12", role: "status", aria_label: t(l, "common.loading"),
                        div { class: "h-6 w-6 animate-spin rounded-full border-2 border-stone-300 border-t-amber-600 dark:border-stone-700 dark:border-t-amber-500" }
                    }
                } else if let ListStatus::RefreshFailed(message) = list_state.status() {
                    div { class: "space-y-2",
                        p { class: "ui-error text-sm", role: "alert", "{message}" }
                        button {
                            r#type: "button", class: "ui-button",
                            onclick: move |_| {
                                if matches!(list.peek().status(), ListStatus::RefreshFailed(_)) {
                                    // The retry control is removed by the refresh; keep
                                    // the next Tab anchored to the list's new contents.
                                    if let Some(region) = results_element.peek().as_ref() {
                                        let _ = region.focus();
                                    }
                                    subscription_list::refresh(list);
                                }
                            },
                            {t(l, "subs.retry_list")}
                        }
                    }
                } else if list_state.subscriptions().is_empty() {
                    div { class: "rounded-md border border-stone-200 p-8 text-center dark:border-stone-800",
                        p { class: "text-sm text-stone-500 dark:text-stone-400", {t(l, "subs.empty")} }
                    }
                } else {
                    div { class: "overflow-x-auto rounded-lg border border-stone-200 dark:border-stone-800",
                        table { class: "subscription-table text-sm", role: "table", aria_label: t(l, "nav.subscriptions"),
                            thead { role: "rowgroup",
                                tr { role: "row", class: "border-b border-stone-200 bg-stone-50 dark:border-stone-800 dark:bg-stone-900",
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-left font-medium text-stone-500 dark:text-stone-400", {t(l, "subs.name")} }
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-left font-medium text-stone-500 dark:text-stone-400", "Slug" }
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-left font-medium text-stone-500 dark:text-stone-400", {t(l, "subs.profile")} }
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-left font-medium text-stone-500 dark:text-stone-400", {t(l, "subs.short_code")} }
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-left font-medium text-stone-500 dark:text-stone-400", {t(l, "nodes.status")} }
                                    th { scope: "col", role: "columnheader", class: "px-4 py-3 text-right font-medium text-stone-500 dark:text-stone-400", {t(l, "nodes.actions")} }
                                }
                            }
                            tbody { role: "rowgroup",
                                for sub in list_state.subscriptions() {
                                    SubscriptionRow { key: "{sub.id}", lang: l, sub: sub.clone(), copied: *copied_id.read() == sub.id,
                                        on_copy: move |id| copy_link(id), on_edit: move |sub| open_edit(sub),
                                        on_rotate: move |sub| do_rotate(sub), on_regenerate: move |sub| open_regenerate(sub),
                                        on_temp_link: move |sub| open_temp_link(sub), on_delete: move |sub| open_delete(sub) }
                                }
                            }
                        }
                    }
                }
                if let ListStatus::MoreFailed(message) = list_state.status() {
                    p { role: "alert", class: "ui-error text-sm", "{message}" }
                }
                if list_state.has_next_page() {
                    button {
                        r#type: "button", class: "node-control",
                        disabled: matches!(list_state.status(), ListStatus::LoadingMore),
                        onclick: move |_| subscription_list::load_more(list),
                        {t(l, "nodes.load_more")}
                    }
                }
            }
        }

        SubscriptionModals {
            lang: props.lang,
            modal,
            f_name,
            f_slug,
            f_template,
            f_profile,
            f_traffic,
            f_expires,
            f_enabled,
            f_temp_expiry,
            form_error,
            saving,
            on_close: close_modal,
            on_submit: do_submit,
        }
    }
}
