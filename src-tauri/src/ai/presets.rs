use serde::Serialize;

use crate::ai::{ProviderKind, oauth::OAuthProvider};

/// A provider the Settings screen offers by name. Presets only pre-fill the endpoint; the user
/// still adds the provider and pastes its key, or signs in where `login` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ProviderKind,
    pub base_url: &'static str,
    pub login: Option<OAuthProvider>,
}

const fn compatible(id: &'static str, name: &'static str, base_url: &'static str) -> Preset {
    Preset {
        id,
        name,
        kind: ProviderKind::OpenAiCompatible,
        base_url,
        login: None,
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "anthropic",
        name: "Anthropic",
        kind: ProviderKind::Anthropic,
        base_url: "https://api.anthropic.com",
        login: None,
    },
    compatible("openai", "OpenAI", "https://api.openai.com/v1"),
    Preset {
        id: "openrouter",
        name: "OpenRouter",
        kind: ProviderKind::OpenAiCompatible,
        base_url: "https://openrouter.ai/api/v1",
        login: Some(OAuthProvider::OpenRouter),
    },
    Preset {
        id: "huggingface",
        name: "Hugging Face",
        kind: ProviderKind::OpenAiCompatible,
        base_url: "https://router.huggingface.co/v1",
        login: Some(OAuthProvider::HuggingFace),
    },
    compatible(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    compatible("groq", "Groq", "https://api.groq.com/openai/v1"),
    compatible("mistral", "Mistral", "https://api.mistral.ai/v1"),
    compatible("deepseek", "DeepSeek", "https://api.deepseek.com/v1"),
    compatible("xai", "xAI", "https://api.x.ai/v1"),
    compatible("together", "Together AI", "https://api.together.xyz/v1"),
    compatible(
        "fireworks",
        "Fireworks AI",
        "https://api.fireworks.ai/inference/v1",
    ),
    compatible("perplexity", "Perplexity", "https://api.perplexity.ai"),
    compatible("cerebras", "Cerebras", "https://api.cerebras.ai/v1"),
    compatible("moonshot", "Moonshot (Kimi)", "https://api.moonshot.ai/v1"),
    compatible("minimax", "MiniMax", "https://api.minimax.io/v1"),
    compatible(
        "opencode-zen",
        "OpenCode Zen",
        "https://opencode.ai/inference/openai/v1",
    ),
    compatible(
        "ollama",
        "Ollama (this computer)",
        "http://localhost:11434/v1",
    ),
    compatible(
        "lmstudio",
        "LM Studio (this computer)",
        "http://localhost:1234/v1",
    ),
];

/// The preset that signs in with `provider`. Each login has exactly one preset, which fixes the
/// endpoint the login's token is allowed to be saved for.
pub fn login_preset(provider: OAuthProvider) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.login == Some(provider))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::normalize_base_url;

    #[test]
    fn every_preset_endpoint_is_an_accepted_base_url() {
        for preset in PRESETS {
            assert_eq!(
                normalize_base_url(preset.base_url).ok().as_deref(),
                Some(preset.base_url),
                "{} must be stored exactly as its preset",
                preset.id
            );
        }
    }

    #[test]
    fn preset_ids_are_unique() {
        let mut ids: Vec<&str> = PRESETS.iter().map(|preset| preset.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before);
    }

    #[test]
    fn each_login_has_one_preset_on_its_own_endpoint() {
        for provider in [OAuthProvider::OpenRouter, OAuthProvider::HuggingFace] {
            let matches = PRESETS.iter().filter(|p| p.login == Some(provider)).count();
            assert_eq!(matches, 1, "{provider:?}");
        }
        assert_eq!(
            login_preset(OAuthProvider::OpenRouter).map(|p| p.base_url),
            Some("https://openrouter.ai/api/v1")
        );
    }

    #[test]
    fn lookup_finds_known_presets_only() {
        let find = |id: &str| PRESETS.iter().find(|preset| preset.id == id);
        assert_eq!(find("groq").map(|p| p.name), Some("Groq"));
        assert_eq!(
            find("moonshot").map(|p| p.base_url),
            Some("https://api.moonshot.ai/v1")
        );
        assert_eq!(
            find("minimax").map(|p| p.base_url),
            Some("https://api.minimax.io/v1")
        );
        assert!(find("claude-plan").is_none());
    }
}
