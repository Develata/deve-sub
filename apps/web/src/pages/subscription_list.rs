//! Reads and paginates the subscription management list.

use std::future::Future;

use dioxus::prelude::*;

use crate::api;
use crate::pages::subscription_types::{ListSubscriptionsResponse, SubscriptionDto};

#[derive(Default)]
pub(super) enum ListStatus {
    #[default]
    Loading,
    Ready,
    LoadingMore,
    RefreshFailed(String),
    MoreFailed(String),
}

#[derive(Default)]
pub(super) struct SubscriptionList {
    subscriptions: Vec<SubscriptionDto>,
    next_cursor: Option<String>,
    status: ListStatus,
    generation: u64,
}

impl SubscriptionList {
    pub(super) fn subscriptions(&self) -> &[SubscriptionDto] {
        &self.subscriptions
    }

    pub(super) fn has_next_page(&self) -> bool {
        self.next_cursor.is_some()
    }

    pub(super) fn status(&self) -> &ListStatus {
        &self.status
    }
}

enum PageRequest {
    Refresh,
    More(String),
}

pub(super) fn use_subscription_list() -> Signal<SubscriptionList> {
    let list = use_signal(SubscriptionList::default);
    use_future(move || request_page(list, PageRequest::Refresh));
    list
}

pub(super) fn refresh(list: Signal<SubscriptionList>) {
    spawn(request_page(list, PageRequest::Refresh));
}

pub(super) fn load_more(list: Signal<SubscriptionList>) {
    let cursor = {
        let state = list.peek();
        if !matches!(state.status, ListStatus::Ready | ListStatus::MoreFailed(_)) {
            return;
        }
        state.next_cursor.clone()
    };
    if let Some(cursor) = cursor {
        spawn(request_page(list, PageRequest::More(cursor)));
    }
}

fn request_page(
    mut list: Signal<SubscriptionList>,
    request: PageRequest,
) -> impl Future<Output = ()> {
    let generation = {
        let mut state = list.write();
        state.generation += 1;
        state.status = match request {
            PageRequest::Refresh => {
                state.subscriptions.clear();
                state.next_cursor = None;
                ListStatus::Loading
            }
            PageRequest::More(_) => ListStatus::LoadingMore,
        };
        state.generation
    };
    async move {
        let path = match &request {
            PageRequest::Refresh => "/subscriptions".to_string(),
            PageRequest::More(cursor) => {
                let encoded = String::from(js_sys::encode_uri_component(cursor));
                format!("/subscriptions?cursor={encoded}")
            }
        };
        let result = api::get::<ListSubscriptionsResponse>(&path).await;
        // A refresh supersedes any continuation. Only the current request can
        // publish rows, advance the cursor, or release the active loading state.
        if list.peek().generation != generation {
            return;
        }
        let mut state = list.write();
        match result {
            Ok(response) => {
                match request {
                    PageRequest::Refresh => state.subscriptions = response.subscriptions,
                    PageRequest::More(_) => state.subscriptions.extend(response.subscriptions),
                }
                state.next_cursor = response.next_cursor;
                state.status = ListStatus::Ready;
            }
            Err(error) => {
                state.status = match request {
                    PageRequest::Refresh => ListStatus::RefreshFailed(error.message),
                    PageRequest::More(_) => ListStatus::MoreFailed(error.message),
                };
            }
        }
    }
}
