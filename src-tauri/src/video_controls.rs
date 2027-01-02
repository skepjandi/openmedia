//! Controls for the video in view in a full-screen feed. A tap on the video shows OpenMedia's own
//! panel (pause, skip back and forward, mute, speed, a seek bar with the time left) in place of the
//! site's tap, and the user can switch it off, or move it up or down, for one site. Around it: the
//! last speed and sound remembered between videos, looping off, and moving on when a video ends.
//! This module turns the choices into one script that runs in the top frame after the feed player.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

const PAGE_SCRIPT: &str = include_str!("video_controls.js");
/// The detectors for players built with a common library, spliced into the page script.
const DETECTORS: &str = include_str!("video_detectors.js");
const DETECTORS_MARKER: &str = "/*@DETECTORS@*/";
/// The volume boost above 100%, spliced into the page script.
const BOOST: &str = include_str!("volume_boost.js");
const BOOST_MARKER: &str = "/*@BOOST@*/";
/// Audio only: the picture hidden and the player asked for its lowest quality, spliced in.
const AUDIO_ONLY: &str = include_str!("audio_only.js");
const AUDIO_ONLY_MARKER: &str = "/*@AUDIO_ONLY@*/";
/// The highest quality the player may use, spliced in when a site caps its video quality.
const QUALITY: &str = include_str!("video_quality.js");
const QUALITY_MARKER: &str = "/*@QUALITY@*/";
/// Ambient glow: the playing video's picture, blurred, behind it, spliced in when chosen.
const AMBIENT_GLOW: &str = include_str!("ambient_glow.js");
const AMBIENT_GLOW_MARKER: &str = "/*@AMBIENT_GLOW@*/";
/// Bilingual subtitles, spliced into the video runtime.
const SUBTITLES: &str = include_str!("video_subtitles.js");
const SUBTITLES_MARKER: &str = "/*@SUBTITLES@*/";
/// Pixels between the panel and the bottom of the page, before the device's safe area.
pub const DEFAULT_HEIGHT: u32 = 16;
/// The highest the panel can be put, and the same cap as the bottom margin.
pub const MAX_HEIGHT: u32 = 200;

/// The seconds the skip buttons and a double tap can jump by.
pub const SKIP_CHOICES: [u32; 4] = [5, 10, 15, 30];
pub const DEFAULT_SKIP: u32 = 10;

/// The heights a video's quality can be capped at, in pixels; 0 is Auto, the player's own choice.
pub const QUALITY_CHOICES: [u32; 5] = [144, 360, 480, 720, 1080];
pub const AUTO_QUALITY: u32 = 0;

fn default_height() -> u32 {
    DEFAULT_HEIGHT
}

fn default_skip() -> u32 {
    DEFAULT_SKIP
}

/// The allowed skip nearest to `seconds`; halfway between two, the shorter one.
fn nearest_skip(seconds: u32) -> u32 {
    SKIP_CHOICES
        .into_iter()
        .min_by_key(|choice| choice.abs_diff(seconds))
        .unwrap_or(DEFAULT_SKIP)
}

/// Reads a skip and snaps it to an allowed value, so a stray number never reaches the page.
fn read_skip<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    u32::deserialize(deserializer).map(nearest_skip)
}

fn read_site_skip<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Option::<u32>::deserialize(deserializer).map(|skip| skip.map(nearest_skip))
}

/// The allowed quality nearest to `height`; Auto stays Auto, and halfway between two the lower one.
fn nearest_quality(height: u32) -> u32 {
    if height == AUTO_QUALITY {
        return AUTO_QUALITY;
    }
    QUALITY_CHOICES
        .into_iter()
        .min_by_key(|choice| choice.abs_diff(height))
        .unwrap_or(AUTO_QUALITY)
}

/// Reads a maximum quality and snaps it to an allowed value, so a stray number never reaches the page.
fn read_quality<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    u32::deserialize(deserializer).map(nearest_quality)
}

fn read_site_quality<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Option::<u32>::deserialize(deserializer).map(|quality| quality.map(nearest_quality))
}

/// What the user chose for every site that has no choice of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VideoControls {
    /// OpenMedia's panel on a tap, in place of the site's own tap. Off until switched on.
    pub panel: bool,
    /// Pixels between the panel and the bottom of the page.
    pub height: u32,
    /// Seconds the back and forward buttons, and a double tap on either side, jump: 5, 10, 15 or 30.
    #[serde(deserialize_with = "read_skip")]
    pub skip: u32,
    /// The panel on a watch page too, in place of the site's own player controls. Off: those
    /// have more than the panel does (captions, quality, chapters), so they are left alone.
    pub full_videos: bool,
    /// Dragging the video down on a watch page shrinks it into the small player. Works with the
    /// panel off; its own switch.
    pub drag_to_mini: bool,
    /// The speed and sound the reader last chose, applied to the next video.
    pub remember: bool,
    /// Stops a video from restarting by itself when it ends.
    pub loop_off: bool,
    /// Scrolls on to the next video when one ends. The page's own buttons are never clicked.
    pub auto_advance: bool,
    /// Lets the reader raise a video's sound above 100%, up to 300%, through a limiter. Off until
    /// switched on; the panel shows no boost control while it is off.
    pub boost: bool,
    /// The picture hidden and the player asked for its lowest quality, so only the sound plays.
    /// Off until switched on; sites that serve a separate low-quality stream save data.
    pub audio_only: bool,
    /// The playing video's picture, blurred, behind it on a desktop or a tablet. Off until
    /// switched on; a phone gets none.
    pub glow: bool,
    /// The highest video quality the player may use; 0 leaves the choice to it.
    #[serde(deserialize_with = "read_quality")]
    pub max_quality: u32,
    /// Translate browser caption tracks into a second subtitle line. Off until switched on.
    pub subtitles: bool,
    /// Default language used for subtitle translation.
    pub subtitle_language: String,
}

impl Default for VideoControls {
    fn default() -> Self {
        Self {
            panel: false,
            height: default_height(),
            skip: default_skip(),
            full_videos: false,
            drag_to_mini: false,
            remember: false,
            loop_off: false,
            auto_advance: false,
            boost: false,
            audio_only: false,
            glow: false,
            subtitles: false,
            subtitle_language: String::new(),
            max_quality: AUTO_QUALITY,
        }
    }
}

/// What the user chose for one site (a registrable domain); a missing field follows
/// [`VideoControls`]. A site with nothing chosen has no entry at all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SiteVideo {
    /// `Some(false)` gives the site its own controls back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_site_skip"
    )]
    pub skip: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_videos: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drag_to_mini: Option<bool>,
    /// The speed and sound last chosen, applied to the next video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remember: Option<bool>,
    /// Stops a video from restarting by itself when it ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_off: Option<bool>,
    /// Scrolls on to the next video when one ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_advance: Option<bool>,
    /// Raises a video's sound above 100% when on, for this site.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boost: Option<bool>,
    /// Hides the picture and asks the player for its lowest quality, for this site.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_only: Option<bool>,
    /// The playing video's picture, blurred, behind it, for this site.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<bool>,
    /// The highest height the player may use for this site; 0 is Auto.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_site_quality"
    )]
    pub max_quality: Option<u32>,
    /// Bilingual subtitles for this site.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitles: Option<bool>,
    /// Per-site language for translated subtitles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle_language: Option<String>,
}

impl SiteVideo {
    pub fn is_empty(&self) -> bool {
        self.panel.is_none()
            && self.height.is_none()
            && self.skip.is_none()
            && self.full_videos.is_none()
            && self.drag_to_mini.is_none()
            && self.remember.is_none()
            && self.loop_off.is_none()
            && self.auto_advance.is_none()
            && self.boost.is_none()
            && self.audio_only.is_none()
            && self.glow.is_none()
            && self.max_quality.is_none()
            && self.subtitle_language.is_none()
            && self.subtitles.is_none()
    }
}

/// The names a screen reader hears on the panel, in the reader's language. The shell owns the
/// translations and hands them over; the page gets them with its choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelLabels {
    /// BCP 47 tag of the language, for the numbers and units the page writes into names.
    pub lang: String,
    pub panel: String,
    pub play: String,
    pub pause: String,
    /// Holds `{time}`, replaced by the seconds skipped.
    pub back: String,
    /// Holds `{time}`, replaced by the seconds skipped.
    pub forward: String,
    pub mute: String,
    pub volume: String,
    pub boost: String,
    pub seek: String,
    pub speed: String,
    pub full_screen: String,
    pub mini_player: String,
    pub captions: String,
    pub audio_track: String,
    pub quality: String,
    pub settings: String,
    pub time_left: String,
    pub duration: String,
    pub go_live: String,
    pub close: String,
    pub expand: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageConfig<'a> {
    #[serde(flatten)]
    controls: &'a VideoControls,
    sites: &'a BTreeMap<String, SiteVideo>,
    labels: Option<&'a PanelLabels>,
}

impl VideoControls {
    /// The script for every page. The page picks its own site's entry out of `sites`. With the
    /// panel off everywhere it still runs, to take away what an earlier run left on a page that
    /// is already open.
    pub fn page_script(
        &self,
        sites: &BTreeMap<String, SiteVideo>,
        labels: Option<&PanelLabels>,
    ) -> String {
        let config = serde_json::to_string(&PageConfig {
            controls: self,
            sites,
            labels,
        })
        .unwrap_or_else(|_| "{}".into());
        let script = PAGE_SCRIPT
            .replace(DETECTORS_MARKER, DETECTORS)
            .replace(BOOST_MARKER, BOOST)
            .replace(AUDIO_ONLY_MARKER, AUDIO_ONLY)
            .replace(AMBIENT_GLOW_MARKER, AMBIENT_GLOW)
            .replace(QUALITY_MARKER, QUALITY)
            .replace(
                SUBTITLES_MARKER,
                &SUBTITLES.replace("/*@CONFIG@*/", &config),
            );
        format!("({script})({config});")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_detectors_are_spliced_in_and_the_marker_is_gone() {
        let script = VideoControls::default().page_script(&BTreeMap::new(), None);
        assert!(!script.contains(SUBTITLES_MARKER));
        assert!(!script.contains(DETECTORS_MARKER));
    }

    #[test]
    fn the_volume_boost_is_spliced_in_and_the_marker_is_gone() {
        let script = VideoControls::default().page_script(&BTreeMap::new(), None);
        assert!(script.contains("function boostSet("));
        assert!(!script.contains(BOOST_MARKER));
    }

    #[test]
    fn the_audio_only_mode_is_spliced_in_and_the_marker_is_gone() {
        let script = VideoControls::default().page_script(&BTreeMap::new(), None);
        assert!(script.contains("function syncAudioOnly("));
        assert!(!script.contains(AUDIO_ONLY_MARKER));
    }

    #[test]
    fn everything_is_off_until_switched_on() {
        assert_eq!(
            serde_json::to_value(VideoControls::default()).unwrap(),
            serde_json::json!({
                "panel": false,
                "height": 16,
                "skip": 10,
                "fullVideos": false,
                "dragToMini": false,
                "remember": false,
                "loopOff": false,
                "autoAdvance": false,
                "boost": false,
                "audioOnly": false,
                "glow": false,
                "maxQuality": 0,
                "subtitles": false,
                "subtitleLanguage": ""
            })
        );
    }

    #[test]
    fn the_script_calls_the_runtime_with_the_choices_and_the_sites() {
        let mut sites = BTreeMap::new();
        sites.insert(
            "youtube.com".to_owned(),
            SiteVideo {
                panel: Some(false),
                ..SiteVideo::default()
            },
        );
        let script = VideoControls::default().page_script(&sites, None);
        assert!(script.ends_with("});"));
        assert!(script.contains(r#""subtitles":false"#));
        assert!(script.contains(r#""sites":{"youtube.com":{"panel":false}}"#));
    }

    #[test]
    fn a_saved_choice_missing_a_field_keeps_its_default() {
        let saved: VideoControls = serde_json::from_str(r#"{"remember":true}"#).unwrap();
        assert!(saved.remember);
        assert!(!saved.panel);
        assert_eq!(saved.height, DEFAULT_HEIGHT);
        assert!(!saved.auto_advance);
    }

    #[test]
    fn choices_saved_before_the_panel_existed_load_without_error() {
        let saved: VideoControls =
            serde_json::from_str(r#"{"seekBar":true,"speed":true,"autoAdvance":true}"#).unwrap();
        assert!(!saved.panel);
        assert!(saved.auto_advance);
    }

    #[test]
    fn a_site_with_nothing_chosen_is_empty() {
        assert!(SiteVideo::default().is_empty());
        assert!(
            !SiteVideo {
                height: Some(40),
                ..SiteVideo::default()
            }
            .is_empty()
        );
    }

    #[test]
    fn every_new_field_makes_a_site_choice_non_empty_and_round_trips() {
        for json in [
            r#"{"remember":false}"#,
            r#"{"loopOff":true}"#,
            r#"{"autoAdvance":false}"#,
            r#"{"boost":true}"#,
            r#"{"audioOnly":true}"#,
            r#"{"glow":true}"#,
            r#"{"subtitles":true}"#,
            r#"{"skip":30}"#,
            r#"{"maxQuality":720}"#,
        ] {
            let site: SiteVideo = serde_json::from_str(json).unwrap();
            assert!(!site.is_empty());
            assert_eq!(serde_json::to_string(&site).unwrap(), json);
        }
        let full = SiteVideo {
            panel: Some(true),
            height: Some(20),
            skip: Some(15),
            full_videos: Some(false),
            drag_to_mini: Some(false),
            remember: Some(true),
            loop_off: Some(true),
            auto_advance: Some(false),
            boost: Some(true),
            audio_only: Some(true),
            glow: Some(true),
            subtitles: None,
            max_quality: Some(720),
            subtitle_language: None,
        };
        assert_eq!(
            serde_json::to_value(full).unwrap(),
            serde_json::json!({
                "panel": true,
                "height": 20,
                "skip": 15,
                "fullVideos": false,
                "dragToMini": false,
                "remember": true,
                "loopOff": true,
                "autoAdvance": false,
                "boost": true,
                "audioOnly": true,
                "glow": true,
                "maxQuality": 720
            })
        );
    }

    #[test]
    fn the_skip_is_ten_seconds_until_chosen() {
        assert_eq!(VideoControls::default().skip, 10);
        let saved: VideoControls = serde_json::from_str(r#"{"remember":true}"#).unwrap();
        assert_eq!(saved.skip, DEFAULT_SKIP);
    }

    #[test]
    fn a_skip_outside_the_allowed_set_snaps_to_the_nearest_one() {
        for (saved, snapped) in [
            (0, 5),
            (7, 5),
            (8, 10),
            (12, 10),
            (13, 15),
            (22, 15),
            (23, 30),
            (999, 30),
            (15, 15),
        ] {
            let general: VideoControls =
                serde_json::from_str(&format!(r#"{{"skip":{saved}}}"#)).unwrap();
            assert_eq!(general.skip, snapped, "general {saved}");
            let site: SiteVideo = serde_json::from_str(&format!(r#"{{"skip":{saved}}}"#)).unwrap();
            assert_eq!(site.skip, Some(snapped), "site {saved}");
        }
    }

    #[test]
    fn a_site_with_only_a_skip_is_not_empty_and_serializes_it() {
        let site = SiteVideo {
            skip: Some(5),
            ..SiteVideo::default()
        };
        assert!(!site.is_empty());
        assert_eq!(serde_json::to_string(&site).unwrap(), r#"{"skip":5}"#);
    }

    #[test]
    fn the_page_gets_the_skip_in_general_and_per_site() {
        let mut sites = BTreeMap::new();
        sites.insert(
            "youtube.com".to_owned(),
            SiteVideo {
                skip: Some(30),
                ..SiteVideo::default()
            },
        );
        let script = VideoControls::default().page_script(&sites, None);
        assert!(script.contains(r#""skip":10"#));
        assert!(script.contains(r#""youtube.com":{"skip":30}"#));
    }

    #[test]
    fn a_quality_outside_the_allowed_set_snaps_to_the_nearest_one() {
        for (saved, snapped) in [
            (0, 0),
            (1, 144),
            (250, 144),
            (300, 360),
            (420, 360),
            (480, 480),
            (600, 480),
            (650, 720),
            (1440, 1080),
        ] {
            let general: VideoControls =
                serde_json::from_str(&format!(r#"{{"maxQuality":{saved}}}"#)).unwrap();
            assert_eq!(general.max_quality, snapped, "general {saved}");
            let site: SiteVideo =
                serde_json::from_str(&format!(r#"{{"maxQuality":{saved}}}"#)).unwrap();
            assert_eq!(site.max_quality, Some(snapped), "site {saved}");
        }
    }

    #[test]
    fn the_quality_is_auto_until_chosen_and_a_site_can_choose_auto() {
        assert_eq!(VideoControls::default().max_quality, AUTO_QUALITY);
        let site: SiteVideo = serde_json::from_str(r#"{"maxQuality":0}"#).unwrap();
        assert!(!site.is_empty());
        assert_eq!(serde_json::to_string(&site).unwrap(), r#"{"maxQuality":0}"#);
    }

    #[test]
    fn the_page_gets_the_quality_in_general_and_per_site() {
        let mut sites = BTreeMap::new();
        sites.insert(
            "youtube.com".to_owned(),
            SiteVideo {
                max_quality: Some(720),
                ..SiteVideo::default()
            },
        );
        let controls = VideoControls {
            max_quality: 480,
            ..VideoControls::default()
        };
        let script = controls.page_script(&sites, None);
        assert!(script.contains(r#""maxQuality":480"#));
        assert!(script.contains(r#""youtube.com":{"maxQuality":720}"#));
    }

    #[test]
    fn the_quality_cap_is_spliced_in_and_the_marker_is_gone() {
        let script = VideoControls::default().page_script(&BTreeMap::new(), None);
        assert!(script.contains("function syncQuality("));
        assert!(!script.contains(QUALITY_MARKER));
    }
}
