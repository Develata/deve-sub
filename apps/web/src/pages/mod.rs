//! Page components for the Deve Sub web frontend.

#![cfg(target_family = "wasm")]

pub mod audit;
pub mod audit_cleanup;
pub mod audit_table;
pub mod audit_types;
pub mod dashboard;
mod dashboard_chart;
pub mod login;
pub mod node_categories;
pub mod node_chain_modal;
pub mod node_import_modal;
pub mod node_override_modal;
pub mod node_selection;
pub mod node_tag_modal;
pub mod node_types;
pub mod nodes;
pub mod settings;
pub mod setup;
pub mod source_types;
pub mod sources;
mod subscription_list;
pub mod subscription_modals;
mod subscription_row;
mod subscription_template_picker;
pub mod subscription_types;
pub mod subscription_selection;
pub mod node_details;
pub mod subscriptions;
pub mod template_gen_modal;
pub mod template_modals;
pub mod template_types;
pub mod template_versions;
pub mod templates;
pub mod twofa_settings;
pub mod user_modals;
pub mod user_types;
pub mod users;
pub mod util;

pub mod node_list;
pub mod node_tag_manager;

pub mod source_modals;

mod modal_dialog;
