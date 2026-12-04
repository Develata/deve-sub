//! Subscription application module: commands for subscription lifecycle and
//! delivery token management.
//!
//! This module orchestrates domain services and port interfaces. It does not
//! execute SQL directly. See `docs/plan/03-architecture.md` §"Lightweight
//! CQRS" and `docs/plan/milestones/M6-subscription-distribution.md` for the
//! milestone blueprint.

pub mod commands;
pub mod delivery;
pub mod error;
mod generation_validation;
mod list_projection;
pub mod scheduler;
pub mod traffic;
pub mod traffic_history;
mod validation;

pub use commands::{
    CreateSubscriptionParams, CreateSubscriptionResult, CreateTempLinkParams, CreateTempLinkResult,
    RotateTokenResult, ShortCodeResult, SubscriptionWithShortCode, UpdateSubscriptionParams,
    create_subscription, create_temp_link, delete_subscription, get_short_code_for_subscription,
    get_subscription, get_subscription_with_short_code, list_subscriptions, regenerate_short_code,
    revoke_temp_link, rotate_token, update_subscription,
};
pub use delivery::{
    DeliveryDeps, DeliveryOutcome, DeliveryResult, deliver_by_short_code, deliver_by_temp_link,
    deliver_subscription, detect_profile_from_user_agent,
};
pub use error::SubscriptionAppError;
pub use generation_validation::SubscriptionValidationDeps;
pub use list_projection::{SubscriptionPageWithShortCodes, list_subscriptions_with_short_codes};
pub use scheduler::GraceTokenCleanupScheduler;
pub use traffic::{
    ManualCorrectionParams, RecordTrafficParams, apply_manual_correction, get_traffic_summary,
    record_traffic,
};
pub use traffic_history::{
    TrafficHistoryPoint, list_traffic_history_for_subscription, list_traffic_history_global,
};
