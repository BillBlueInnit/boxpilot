//! BoxPilot core: subscription conversion, sing-box configuration and process
//! management. Contains no UI code.

mod archive;
pub mod clash_api;
pub mod config;
pub mod convert;
pub mod core_download;
pub mod engine;
pub mod fetch;
pub mod geo;
pub mod model;
pub mod process;
pub mod routing;
pub mod rules;
pub mod speed;
pub mod store;
pub mod sys;
pub use archive::extract as extract_archive;

pub use engine::{
    CoreDownloadState, CoreFailure, CoreStatus, Engine, Event, Msg, NoticeKind, ProxyGroup,
    ProxyMember, ResetScope,
};

/// For locks guarding a serial operation or a self-contained collection.
/// The engine's composite state has its own poison policy.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| {
        log::error!(
            "recovering poisoned mutex for {}",
            std::any::type_name::<T>()
        );
        mutex.clear_poison();
        poison.into_inner()
    })
}
