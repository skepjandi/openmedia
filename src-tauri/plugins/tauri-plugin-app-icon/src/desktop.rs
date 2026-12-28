use std::marker::PhantomData;

use serde::de::DeserializeOwned;
use tauri::{AppHandle, Runtime, plugin::PluginApi};

use crate::{Error, IconState, Result};

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> Result<AppIcon<R>> {
    Ok(AppIcon(PhantomData))
}

/// Only iOS and Android switch icons; on a desktop the icon is the one the app ships with.
pub struct AppIcon<R: Runtime>(PhantomData<fn() -> R>);

impl<R: Runtime> AppIcon<R> {
    pub fn current(&self, _all: &[&str]) -> Result<IconState> {
        Ok(IconState {
            supported: false,
            name: None,
        })
    }

    pub fn set(&self, _name: Option<&str>, _all: &[&str]) -> Result<IconState> {
        Err(Error::Unsupported)
    }
}
