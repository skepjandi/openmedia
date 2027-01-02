mod accessibility;
mod ad_block;
mod ai;
mod app_icon;
mod autoplay;
pub mod background;
pub mod backup;
mod block_categories;
mod boot;
mod clear_data;
mod collectors;
mod color_pick;
mod commands;
mod dark_mode;
#[cfg(desktop)]
mod desktop_menu;
mod downloads;
mod entitlement;
pub mod error;
mod favorite_lock;
mod favorite_lock_commands;
mod file_export;
mod fill;
mod find_in_page;
mod focus_session;
mod focus_session_commands;
mod gpc;
mod grayscale;
mod hover_preview;
mod identity;
mod identity_commands;
mod identity_fill;
mod import;
mod import_commands;
mod incognito;
#[cfg(test)]
mod js_syntax;
mod keyboard;
mod library;
mod link_clean;
mod offline_reading;
mod page_audit;
mod page_capture;
mod page_scripts;
mod page_translate;
mod password_gen;
mod picker;
mod picker_commands;
mod profiles;
mod proxy;
mod reader_mode;
mod recipe_library;
pub mod recipes;
mod reference_commands;
mod reference_overlay;
mod rule_editor;
mod schedule;
mod secrets;
mod self_update;
mod share;
mod shortcuts;
mod sites;
mod snippets;
mod system_link;
mod tech_detect;
mod tiles;
mod totp;
mod usage;
mod usage_commands;
mod usage_lock;
mod usage_opens;
mod usage_paths;
mod user_filters;
mod vault;
mod video_controls;

use tauri::{Emitter, Manager};
use tauri_plugin_siteview::SiteviewExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[allow(clippy::expect_used, reason = "a failed startup is unrecoverable")]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        // Not `get_webview_window`: that finds nothing once a page is open in the window.
        if let Some(window) = app.get_window("main") {
            // A minimized window ignores `set_focus`.
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    let builder = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(page_scripts::opener())
        .plugin(tauri_plugin_siteview::init())
        .plugin(tauri_plugin_billing::init())
        .plugin(tauri_plugin_app_icon::init());
    #[cfg(all(desktop, feature = "self-update"))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(desktop)]
    let builder = builder.plugin(page_scripts::dialog());
    #[cfg(desktop)]
    let builder = builder.on_menu_event(desktop_menu::handle);
    builder
        .setup(|app| {
            #[cfg(desktop)]
            desktop_menu::install(app.handle())?;
            // The shell draws the title bar and window buttons itself (`DesktopTitleBar`).
            #[cfg(any(windows, target_os = "linux"))]
            if let Some(window) = app.get_webview_window("main") {
                window.set_decorations(false)?;
                // Windows keeps a system-drawn frame strip (a 1 px border, 2 px or more at higher
                // display scales) along the edges of a frameless window that has a shadow, and
                // paints it light and shimmering above the shell's own dark bar. Without the
                // shadow the page area reaches the window's very edge and nothing is left to draw.
                #[cfg(windows)]
                window.set_shadow(false)?;
            }
            let data_dir = app.path().app_data_dir()?;
            let profiles = profiles::Profiles::load(data_dir.clone())?;
            let stores = profiles.open(profiles.active()?)?;
            app.manage(profiles);
            let library = &stores.library;
            let ad_block_enabled = library.ad_block_enabled()?;
            let cookie_notices_enabled = library.cookie_notices_enabled()?;
            let user_filters = library.user_filters()?;
            let block_categories = library.block_categories()?;
            let background_media = library.background_media_sites()?;
            let picture_in_picture = library.picture_in_picture_sites()?;
            let desktop_sites = library.desktop_sites()?;
            stores.manage(app.handle());
            // Off the setup thread: on iOS the plugin answers from the main thread, which is the
            // thread running this closure, so asking from here would wait for itself.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                // The list reaches the site views once; a failure leaves every site pausing.
                let _ = commands::push_background_media(&handle, background_media);
                // Likewise: a failure leaves picture-in-picture off everywhere.
                let _ = commands::push_picture_in_picture(&handle, picture_in_picture);
                // Likewise: a failure leaves every site with the device's own page.
                let _ = commands::push_desktop_sites(&handle, desktop_sites);
                // Deleted profiles' site data no page holds any more; see `profiles.rs`.
                profiles::erase_site_data(&handle);
                // Favorite stores a removal could not erase last time; they stay pending until gone.
                let library = handle.state::<library::Library>();
                let _ = commands::erase_pending_favorite_stores(&handle, &library);
            });
            app.manage(incognito::Incognito::default());
            app.manage(import::ImportState::default());
            app.manage(import_commands::Unlock::default());
            let emitter = app.handle().clone();
            let reporter = app.handle().clone();
            let downloads = downloads::Manager::load(
                data_dir.join("downloads.json"),
                app.path()
                    .download_dir()
                    .unwrap_or_else(|_| data_dir.join("downloads")),
                Box::new(move |download| {
                    let _ = emitter.emit("downloads:changed", download);
                }),
                Box::new(move |message| {
                    let _ = reporter.emit("downloads:save-failed", message);
                }),
            )?;
            app.manage(downloads);
            app.manage(collectors::preview::Previews::default());
            app.manage(share::Shares::from_build());
            let ad_block = ad_block::AdBlock::bundled(app.path().app_cache_dir()?.join("ad-block"));
            app.manage(ad_block.clone());
            if ad_block_enabled {
                // Convert the optional bundled groups selected by this profile.
                tauri::async_runtime::spawn_blocking(move || {
                    ad_block.rule_lists_for(
                        true,
                        cookie_notices_enabled,
                        &block_categories,
                        &user_filters,
                    )
                });
            }
            let usage = usage::Usage::load(data_dir.join("usage.json"))?;
            usage.retire_public_suffix_sites(&app.state::<library::Library>().favorite_hosts()?)?;
            app.manage(usage);
            app.manage(favorite_lock::FavoriteLocks::default());
            app.manage(clear_data::AutoClear::default());
            #[cfg(desktop)]
            clear_data::spawn_watcher(app.handle().clone());
            let gate_app = app.handle().clone();
            app.siteview()
                .set_navigation_gate(std::sync::Arc::new(move |url: &url::Url| {
                    focus_session_commands::navigation_permitted(
                        &gate_app.state::<usage::Usage>(),
                        url,
                    )
                    .unwrap_or(false)
                }));
            let focus_snapshot = app.state::<usage::Usage>().focus_gate_snapshot()?;
            let focus_app = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                // iOS and Android answer plugin calls on the main thread; setup is on that thread.
                let _ = focus_app.siteview().set_focus_gate(focus_snapshot);
            });
            let header_app = app.handle().clone();
            app.siteview()
                .set_request_header_policy(std::sync::Arc::new(
                    move |page: &url::Url, request: &url::Url| {
                        header_app
                            .state::<library::Library>()
                            .with_gpc(|mode, sites| gpc::request_header(mode, sites, page, request))
                            .ok()
                            .flatten()
                    },
                ));
            app.manage(ai::agent::Agent::default());
            app.manage(ai::rule_repair::RuleRepairs::default());
            app.manage(ai::collector_agent::Authoring::default());
            app.manage(ai::data_agent::DataChats::default());
            app.manage(ai::tabs::Grants::default());
            app.manage(ai::translation::Translations::default());
            app.manage(ai::gloss::Glosses::default());
            app.manage(ai::rewrite::Rewrites::default());
            app.manage(ai::page_translation::PageTranslations::default());
            app.manage(ai::pdf_assistant::PdfAssistant::default());
            app.manage(ai::page_actions::Runs::default());
            app.manage(ai::video_subtitles::PreparedSubtitles::default());
            app.manage(ai::usercss_assistant::UserCssAssistant::default());
            app.manage(ai::userscript_review::Reviews::default());
            let app_handle = app.handle().clone();
            tauri::Listener::listen(app, "siteview:closed", move |event| {
                if let Ok(session) = serde_json::from_str::<String>(event.payload()) {
                    app_handle
                        .state::<ai::tabs::Grants>()
                        .close_session(&session);
                    app_handle
                        .state::<ai::page_actions::Runs>()
                        .stop_session(&session);
                }
            });
            app.manage(ai::hub::Hubs::default());
            app.manage(picker::Picker::default());
            app.manage(reference_overlay::Layer::default());
            app.manage(commands::Secrets(Box::new(secrets::KeychainStore)));
            // The start page opens now, on another thread, while the shell boots; see `boot.rs`.
            let boot = boot::Boot::start(app.handle(), &app.state::<library::Library>())?;
            app.manage(boot);
            app.manage(entitlement::Entitlement::from_build());
            collectors::commands::refresh_widgets(app.handle());
            entitlement::start(app.handle());
            collectors::commands::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            entitlement::get_entitlement,
            entitlement::refresh_entitlement,
            entitlement::get_offerings,
            entitlement::purchase_package,
            entitlement::restore_purchases,
            app_icon::get_app_icon,
            app_icon::set_app_icon,
            downloads::downloads_state,
            downloads::downloads_set_settings,
            downloads::downloads_add,
            downloads::downloads_add_text,
            downloads::downloads_pause,
            downloads::downloads_resume,
            downloads::downloads_cancel,
            downloads::downloads_remove,
            downloads::downloads_clear_finished,
            downloads::downloads_open,
            downloads::downloads_reveal,
            downloads::downloads_preview,
            downloads::pdf_tools::downloads_pdf_merge,
            downloads::pdf_tools::downloads_pdf_extract,
            downloads::pdf_tools::downloads_pdf_split,
            downloads::pdf_tools::downloads_pdf_sign,
            commands::pdf_ai_prepare,
            commands::pdf_ai_send,
            commands::pdf_ai_cancel,
            downloads::downloads_sniff,
            downloads::save_media_candidate,
            downloads::save_media_confirm,
            downloads::downloads_thumbnail,
            keyboard::page_scroll,
            keyboard::set_page_zoom,
            keyboard::focus_keyboard,
            keyboard::set_menu_shortcuts,
            commands::get_state,
            commands::set_favorites,
            commands::set_folders,
            commands::set_site_favorite,
            commands::set_last_url,
            commands::add_history,
            commands::clear_history,
            commands::forget_profile_data,
            commands::set_forget_keep_sites,
            commands::set_forget_on_exit,
            commands::remove_history,
            commands::record_usage,
            commands::get_usage,
            commands::clear_usage,
            usage_commands::get_usage_limits,
            usage_commands::set_usage_limit,
            usage_commands::set_usage_section_limit,
            usage_commands::set_usage_blocked,
            favorite_lock_commands::favorite_lock_status,
            favorite_lock_commands::favorite_lock_unlock,
            favorite_lock_commands::favorite_lock_leave,
            favorite_lock_commands::favorite_lock_resume,
            usage_commands::set_usage_schedule,
            usage_commands::set_usage_pause,
            usage_commands::set_usage_pause_enabled,
            usage_commands::set_usage_pause_options,
            usage_commands::set_usage_open_policy,
            usage_commands::begin_usage_open,
            usage_commands::get_usage_opens,
            usage_commands::set_usage_path_section,
            usage_commands::remove_usage_path_section,
            usage_commands::record_usage_path,
            usage_commands::get_usage_path_seconds,
            usage_commands::get_usage_lock,
            usage_commands::enable_usage_lock,
            usage_commands::request_usage_unlock,
            usage_commands::cancel_usage_unlock,
            usage_commands::lift_usage_lock,
            usage_commands::protect_usage_option,
            usage_commands::unprotect_usage_option,
            focus_session_commands::get_focus_session,
            focus_session_commands::start_focus_session,
            focus_session_commands::end_focus_session,
            focus_session_commands::focus_session_permits,
            incognito::unlock_incognito,
            incognito::biometry_kind,
            incognito::enter_incognito,
            incognito::exit_incognito,
            incognito::get_incognito_favorites,
            incognito::set_incognito_favorites,
            incognito::get_incognito_folders,
            incognito::set_incognito_folders,
            backup::data_backup_restore,
            backup::data_backup_export,
            backup::data_backup_preview,
            profiles::profiles_list,
            profiles::profile_create,
            profiles::profile_update,
            profiles::profile_proxy_set,
            profiles::profile_proxy_credentials_set,
            profiles::profile_proxy_credentials_delete,
            profiles::profile_delete,
            profiles::profile_switch,
            commands::complete_onboarding,
            commands::reset_onboarding,
            commands::open_external,
            commands::set_theme,
            commands::set_locale,
            commands::set_search_engine,
            commands::set_custom_search_engines,
            commands::set_active_custom_search_engine,
            commands::set_bookmark,
            commands::remove_bookmark,
            commands::move_bookmark,
            commands::add_bookmark_folder,
            commands::rename_bookmark_folder,
            commands::remove_bookmark_folder,
            commands::set_start_page,
            commands::set_command_bar_mode,
            commands::set_sheet_tools,
            commands::refresh_icons,
            commands::get_icons,
            commands::open_site,
            commands::adopt_boot_session,
            commands::set_ad_block,
            commands::set_block_popups,
            commands::set_ask_before_http,
            commands::http_request_needs_approval,
            commands::allow_http_request,
            commands::set_cookie_notices,
            commands::set_block_category,
            commands::check_user_filters,
            commands::usercss_convert,
            commands::userscript_convert,
            commands::userscript_review_prepare,
            commands::userscript_review_send,
            commands::userscript_review_cancel,
            commands::usercss_save,
            commands::get_user_filters,
            commands::set_user_filters,
            commands::set_ad_block_disabled_site,
            commands::set_preload_favorites,
            commands::system_link_prompt,
            commands::system_link_open,
            commands::set_system_links,
            commands::set_system_link_disabled_site,
            commands::get_sites,
            commands::get_focus_modes,
            commands::save_focus_mode,
            commands::remove_focus_mode,
            commands::set_site_option,
            commands::recipes_observe_rule_health,
            commands::recipes_disable_rule,
            commands::recipes_enable_rule,
            commands::recipes_dismiss_rule_health,
            commands::recipes_undo_rule_repair,
            commands::recipes_repair_prepare,
            commands::recipes_repair_send,
            commands::recipes_repair_accept,
            commands::recipes_repair_reject,
            commands::set_local_mute_words,
            commands::set_local_block_list,
            commands::export_block_lists,
            commands::import_block_lists,
            collectors::commands::collectors_list,
            collectors::commands::collector_get,
            collectors::commands::collector_alert_rule,
            collectors::commands::collector_set_alert_rule,
            collectors::commands::collector_set_enabled,
            collectors::commands::collector_set_interval,
            collectors::commands::collectors_background_get,
            collectors::commands::collectors_background_set_enabled,
            collectors::commands::collector_set_background,
            collectors::commands::collector_run,
            collectors::commands::collectors_tick,
            collectors::commands::collector_resume,
            collectors::commands::collector_clear_data,
            collectors::commands::collector_add,
            collectors::commands::collector_remove,
            collectors::commands::collector_fork,
            collectors::commands::dashboard_page,
            collectors::commands::dashboard_panel,
            collectors::commands::item_detail,
            collectors::commands::item_watch,
            collectors::commands::collector_export,
            collectors::commands::collector_sinks_list,
            collectors::commands::collector_sink_save,
            collectors::commands::collector_sink_delete,
            collectors::commands::collector_sink_test,
            collectors::commands::widgets_list,
            collectors::commands::widgets_set_default,
            collectors::commands::widgets_pin,
            collectors::commands::widgets_local_list,
            collectors::commands::widgets_local_save,
            collectors::commands::widgets_local_delete,
            collectors::commands::widgets_local_reorder,
            recipe_library::library_list,
            recipe_library::library_preview,
            recipe_library::recipe_preview,
            recipe_library::library_install,
            recipe_library::library_uninstall,
            recipe_library::onboarding_options,
            recipe_library::onboarding_apply,
            share::commands::share_status_available,
            share::commands::share_start,
            share::commands::share_status,
            share::commands::share_open,
            share::commands::share_cancel,
            share::commands::collectors_share_preview,
            share::commands::collectors_share_start,
            share::commands::share_account,
            share::commands::share_sign_out,
            share::feedback::feedback_totals,
            share::feedback::feedback_mine,
            share::feedback::feedback_reviews,
            share::feedback::feedback_count_download,
            share::feedback::feedback_vote,
            share::feedback::feedback_save_review,
            share::feedback::feedback_delete_review,
            share::feedback::feedback_report,
            share::feedback::feedback_sign_in,
            share::feedback::set_count_downloads,
            snippets::snippet_settings,
            snippets::snippet_save,
            snippets::snippet_delete,
            snippets::snippet_set_triggers,
            snippets::snippet_set_trigger_site,
            snippets::snippet_insert,
            identity_fill::identity_detect,
            identity_fill::identity_fill,
            commands::set_bottom_margin,
            commands::set_site_bottom_margin,
            commands::bottom_margin_for,
            commands::set_site_background_media,
            commands::set_site_picture_in_picture,
            commands::set_site_desktop,
            commands::find_in_page,
            offline_reading::offline_pages_list,
            offline_reading::offline_page_save,
            offline_reading::offline_page_remove,
            offline_reading::offline_page_for_url,
            commands::print_page,
            commands::reader_extract,
            commands::find_in_page_step,
            commands::find_in_page_clear,
            commands::page_audit,
            commands::page_audit_highlight,
            commands::share_page,
            commands::clean_link,
            commands::clear_browsing_data,
            commands::clear_capabilities,
            commands::auto_clear_supported,
            commands::set_auto_clear_idle_minutes,
            commands::mark_active,
            commands::set_clear_media_playing,
            commands::site_permissions,
            commands::set_site_permission,
            commands::remove_site_permission,
            import_commands::import_browsers,
            import_commands::import_from_browser,
            import_commands::import_from_folder,
            import_commands::import_folder_choices,
            import_commands::import_read,
            import_commands::import_cancel,
            import_commands::import_apply,
            import_commands::vault_unlock,
            import_commands::vault_lock,
            import_commands::vault_list,
            import_commands::vault_count_for_page,
            import_commands::vault_matches,
            import_commands::vault_reveal,
            import_commands::vault_delete,
            import_commands::vault_clear,
            import_commands::vault_fill,
            import_commands::vault_add_login,
            import_commands::vault_update_login,
            import_commands::vault_generate_password,
            import_commands::vault_totp_code,
            identity_commands::identity_list,
            identity_commands::identity_save,
            identity_commands::identity_delete,
            identity_commands::identity_sample,
            commands::set_back_button,
            commands::set_color_picker,
            commands::color_pick_start,
            commands::color_pick_read,
            commands::color_pick_accept,
            commands::color_pick_cancel,
            picker_commands::picker_start,
            picker_commands::picker_read,
            reference_commands::reference_settings,
            reference_commands::reference_pick,
            page_capture::page_capture_capabilities,
            page_capture::save_page_image,
            file_export::save_export_file,
            reference_commands::reference_update,
            reference_commands::reference_read,
            reference_commands::reference_stop,
            rule_editor::rule_editor_add,
            rule_editor::rule_editor_update,
            picker_commands::picker_widen,
            picker_commands::picker_narrow,
            picker_commands::picker_preview,
            picker_commands::picker_accept,
            picker_commands::picker_block_account,
            picker_commands::picker_undo,
            picker_commands::picker_cancel,
            commands::set_tech_detector,
            commands::set_reference_overlay,
            commands::set_collectors_button,
            commands::set_bookmark_button,
            commands::set_reload_button,
            commands::set_fan_button_hidden,
            commands::tech_detect,
            commands::set_accessibility,
            commands::set_video_controls,
            commands::set_video_panel_labels,
            commands::set_site_video_controls,
            commands::set_dark_mode,
            commands::set_site_dark_mode,
            commands::set_grayscale,
            commands::set_site_grayscale,
            commands::set_usage_grayscale,
            commands::set_autoplay,
            commands::set_site_autoplay,
            commands::set_hover_preview,
            commands::set_site_hover_preview,
            commands::set_gpc,
            shortcuts::shortcuts_publish,
            shortcuts::shortcuts_take_pending,
            shortcuts::shortcuts_can_pin_favorite,
            shortcuts::shortcuts_pin_favorite,
            shortcuts::shortcuts_open_shortcuts_app,
            commands::set_site_gpc,
            commands::ai_state,
            commands::ai_save_provider,
            commands::ai_delete_provider,
            commands::ai_set_key,
            commands::ai_remove_key,
            ai::login_commands::ai_presets,
            ai::login_commands::ai_oauth_login,
            ai::login_commands::ai_chatgpt_status,
            ai::login_commands::ai_chatgpt_sign_in,
            ai::login_commands::ai_chatgpt_sign_out,
            commands::ai_set_active,
            commands::ai_test,
            commands::set_ai_preview,
            commands::set_ai_compact_snapshot,
            commands::reader_translate_prepare,
            commands::reader_translate_send,
            commands::reader_translate_cancel,
            commands::gloss_prepare,
            commands::gloss_send,
            commands::gloss_cancel,
            commands::vocabulary_list,
            commands::vocabulary_save,
            commands::vocabulary_review,
            commands::vocabulary_remove,
            commands::rewrite_prepare,
            commands::set_assistant_rewrite,
            commands::set_assistant_rewrite_disabled_site,
            commands::rewrite_send,
            commands::rewrite_apply,
            commands::rewrite_cancel,
            commands::video_subtitles_prepare,
            commands::video_subtitles_send,
            commands::video_subtitles_cancel,
            commands::video_subtitles_update,
            commands::video_subtitles_stop,
            commands::page_translate_prepare,
            commands::set_page_translate_excluded_site,
            commands::page_translate_send,
            commands::page_translate_update,
            commands::page_translate_stop,
            commands::ai_page_action_prepare,
            commands::ai_page_action_send,
            commands::ai_page_action_approve,
            commands::ai_page_action_skip,
            commands::ai_page_action_stop,
            commands::ai_prepare,
            commands::usercss_ai_prepare,
            commands::usercss_ai_send,
            commands::usercss_ai_cancel,
            ai::collector_commands::collector_author_send,
            ai::collector_commands::widget_author_send,
            ai::collector_commands::widget_author_preview,
            ai::collector_commands::widget_author_accept_collector,
            ai::collector_commands::collector_author_accept,
            ai::collector_commands::collector_author_discard,
            ai::collector_commands::collector_author_reset,
            ai::collector_commands::collector_author_preview,
            ai::collector_commands::collector_data_ask,
            ai::collector_commands::collector_data_preview,
            ai::collector_commands::collector_data_reset,
            commands::ai_send,
            commands::ai_accept,
            commands::collector_tabs_list,
            commands::collector_tabs_attach,
            commands::collector_tabs_end,
            commands::ai_reject,
            commands::ai_hub_build,
            commands::ai_hub_accept,
            commands::ai_hub_reject,
            commands::chat_list,
            commands::chat_save,
            commands::chat_delete,
            commands::chat_clear,
            self_update::app_info,
            self_update::app_update_check,
            self_update::app_update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, _event| {
            // The event loop ends in `process::exit`, whose C++ destructors meet web views that
            // are still alive: Chromium aborts, and Android counts every close as a crash.
            #[cfg(target_os = "android")]
            if matches!(_event, tauri::RunEvent::Exit) {
                // SAFETY: ends the process at once; nothing of it runs afterwards.
                unsafe { libc::_exit(0) }
            }
        });
}
