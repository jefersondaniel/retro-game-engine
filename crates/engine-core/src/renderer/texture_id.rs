//! Process-unique numeric identities for extracted texture resources.
//!
//! Public texture snapshots retain their established `u64` identity fields.
//! IDs are assigned from this checked, never-reused process allocator rather
//! than derived from public handles or private runtime-owner identities, so a
//! host residency cache can safely outlive and be reused by a renderer.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::Result;

static NEXT_TEXTURE_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn allocate_texture_id() -> Result<u64> {
    NEXT_TEXTURE_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
            next.checked_add(1)
        })
        .map_err(|_| anyhow::anyhow!("process texture resource ID space is exhausted"))
}
