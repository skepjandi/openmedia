//! The saved identities as Tauri commands. Listing, saving and deleting need the same device-owner
//! unlock as the vault; a sample is random, not stored, and needs none.

use tauri::State;
use uuid::Uuid;

use crate::commands::Secrets;
use crate::error::Result;
use crate::identity::{self, Identities, Identity};
use crate::import_commands::Unlock;

#[tauri::command]
pub fn identity_list(
    unlock: State<'_, Unlock>,
    identities: State<'_, Identities>,
    secrets: State<'_, Secrets>,
) -> Result<Vec<Identity>> {
    unlock.require()?;
    identities.list(secrets.0.as_ref())
}

#[tauri::command]
pub fn identity_save(
    unlock: State<'_, Unlock>,
    identities: State<'_, Identities>,
    secrets: State<'_, Secrets>,
    identity: Identity,
) -> Result<()> {
    unlock.require()?;
    identities.save(secrets.0.as_ref(), identity)
}

#[tauri::command]
pub fn identity_delete(
    unlock: State<'_, Unlock>,
    identities: State<'_, Identities>,
    secrets: State<'_, Secrets>,
    id: Uuid,
) -> Result<()> {
    unlock.require()?;
    identities.delete(secrets.0.as_ref(), id)
}

#[tauri::command]
pub fn identity_sample() -> Result<Identity> {
    identity::sample()
}
