//! Loads the complete template catalog for one create-subscription dialog.

use std::collections::HashSet;

use dioxus::prelude::*;

use crate::api::{ApiError, get_with_deadline, request_deadline};
use crate::i18n::{Language, t};
use crate::pages::template_types::{ListTemplatesResponse, TemplateDto};

enum CatalogError {
    Incomplete,
    Request(ApiError),
}

enum Catalog {
    Loading,
    Ready(Vec<TemplateDto>),
    Failed(CatalogError),
}

#[component]
pub(super) fn SubscriptionTemplatePicker(lang: Signal<Language>, selected: Signal<String>) -> Element {
    let mut selected = selected;
    let mut catalog = use_signal(|| Catalog::Loading);
    // This task belongs to the picker instance. Closing the dialog drops it
    // before a late response can write into a subsequent create draft.
    let mut load = use_future(move || async move {
        match load_catalog().await {
            Ok(templates) => {
                if let Some(first) = templates.first() {
                    selected.set(first.id.clone());
                }
                catalog.set(Catalog::Ready(templates));
            }
            Err(error) => catalog.set(Catalog::Failed(error)),
        }
    });
    let l = *lang.read();
    let state = catalog.read();
    match &*state {
        Catalog::Loading => rsx! {
            p { class: "text-sm text-stone-600 dark:text-stone-400", role: "status",
                {t(l, "subs.loading_templates")}
            }
        },
        Catalog::Ready(templates) if templates.is_empty() => rsx! {
            p { class: "text-sm text-stone-600 dark:text-stone-400", role: "status",
                {t(l, "subs.no_template")}
            }
        },
        Catalog::Ready(templates) => rsx! {
            div {
                label { r#for: "subscription-template", class: "block text-sm font-medium",
                    {t(l, "subs.template")}
                }
                select { id: "subscription-template", class: "source-input", value: "{selected}",
                    onchange: move |event| selected.set(event.value()),
                    for template in templates {
                        option { value: "{template.id}", "{template.name}" }
                    }
                }
            }
        },
        Catalog::Failed(error) => {
            let message = match error {
                CatalogError::Incomplete => t(l, "subs.templates_incomplete"),
                CatalogError::Request(error) if error.message.is_empty() => {
                    t(l, "subs.templates_incomplete")
                }
                CatalogError::Request(error) => error.message.as_str(),
            };
            rsx! {
                div { class: "space-y-2",
                    p { class: "ui-error text-sm", role: "alert", "{message}" }
                    button { r#type: "button", class: "ui-button",
                        onclick: move |_| {
                            if matches!(&*catalog.peek(), Catalog::Failed(_)) {
                                catalog.set(Catalog::Loading);
                                load.restart();
                            }
                        },
                        {t(l, "subs.retry_templates")}
                    }
                }
            }
        }
    }
}

async fn load_catalog() -> Result<Vec<TemplateDto>, CatalogError> {
    let deadline = request_deadline();
    let mut templates = Vec::new();
    let mut path = "/templates?limit=100".to_string();
    let mut cursors = HashSet::new();
    loop {
        let response = get_with_deadline::<ListTemplatesResponse>(&path, &deadline)
            .await
            .map_err(CatalogError::Request)?;
        templates.extend(response.templates);
        let Some(cursor) = response.next_cursor else {
            return Ok(templates);
        };
        if !cursors.insert(cursor.clone()) {
            return Err(CatalogError::Incomplete);
        }
        let encoded = String::from(js_sys::encode_uri_component(&cursor));
        path = format!("/templates?limit=100&cursor={encoded}");
    }
}
