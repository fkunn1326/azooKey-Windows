use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub mod server_process;

// Tonic's generated API requires its unboxed Status return type, and newer Clippy flags the
// `#[must_use]` that async_trait adds to its generated service methods.
#[allow(clippy::result_large_err, clippy::double_must_use)]
pub mod proto {
    include!(concat!(env!("OUT_DIR"), "/azookey.rs"));
    include!(concat!(env!("OUT_DIR"), "/window.rs"));
    pub const FILE_DESCRIPTOR_SET: &[u8] =
        tonic::include_file_descriptor_set!("azookey_service_descriptor");
}

fn get_config_root() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .join("Azookey")
}

const SETTINGS_FILENAME: &str = "settings.json";
const CONFIG_RECHECK: std::time::Duration = std::time::Duration::from_millis(500);

/// Independent verification processes use a separate instance without touching the installed IME.
/// Every Windows session runs its own engine, so the session ID keeps users apart.
pub fn pipe_path(name: &str) -> String {
    let instance = std::env::var("AZOOKEY_INSTANCE").unwrap_or_default();
    format!(r"\\.\pipe\{name}{instance}-{}", current_session_id())
}

fn current_session_id() -> u32 {
    use windows::Win32::System::{
        RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId,
    };
    // On failure this stays u32::MAX, which names no engine's pipe.
    let mut session = u32::MAX;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    session
}

/// Pipe names are machine-wide, so a user in another session could create ours first.
/// Refuse to talk to a pipe server that does not run in this session.
pub fn verify_pipe_server(handle: std::os::windows::io::RawHandle) -> std::io::Result<()> {
    use windows::Win32::{Foundation::HANDLE, System::Pipes::GetNamedPipeServerSessionId};
    let mut session = 0;
    unsafe { GetNamedPipeServerSessionId(HANDLE(handle), &mut session) }
        .map_err(std::io::Error::other)?;
    if session != current_session_id() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("Pipe server runs in another session: {session}"),
        ));
    }
    Ok(())
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ZenzaiConfig {
    #[serde(default)]
    pub enable: bool,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub personalization: bool,
    #[serde(default)]
    pub personalization_path: String,
    #[serde(default = "default_zenzai_backend")]
    pub backend: String,
    #[serde(default = "default_zenzai_inference_limit")]
    pub inference_limit: usize,
    #[serde(default)]
    pub model_path: String,
    #[serde(default)]
    pub command_path: String,
    #[serde(default = "default_zenzai_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default)]
    pub prediction: bool,
    #[serde(default = "default_zenzai_prediction_token_limit")]
    pub prediction_token_limit: usize,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct MagicConversionConfig {
    #[serde(default)]
    pub enable: bool,
    #[serde(default)]
    pub command_path: String,
    #[serde(default = "default_magic_conversion_timeout_ms")]
    pub timeout_ms: u64,
}

impl Default for MagicConversionConfig {
    fn default() -> Self {
        Self {
            enable: false,
            command_path: String::new(),
            timeout_ms: default_magic_conversion_timeout_ms(),
        }
    }
}

impl Default for ZenzaiConfig {
    fn default() -> Self {
        ZenzaiConfig {
            enable: false,
            profile: "".to_string(),
            personalization: false,
            personalization_path: "".to_string(),
            backend: default_zenzai_backend(),
            inference_limit: default_zenzai_inference_limit(),
            model_path: "".to_string(),
            command_path: "".to_string(),
            timeout_ms: default_zenzai_timeout_ms(),
            prediction: false,
            prediction_token_limit: default_zenzai_prediction_token_limit(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LearningConfig {
    #[serde(default = "default_enabled")]
    pub enable: bool,
}

impl Default for LearningConfig {
    fn default() -> Self {
        LearningConfig {
            enable: default_enabled(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ConversionConfig {
    #[serde(default)]
    pub live_conversion: bool,
    #[serde(default = "default_enabled")]
    pub prediction: bool,
    #[serde(default = "default_enabled")]
    pub typo_correction: bool,
    #[serde(default = "default_enabled")]
    pub dynamic_candidates: bool,
    #[serde(default = "default_input_style")]
    pub input_style: String,
    #[serde(default)]
    pub custom_input_table_path: String,
    #[serde(default = "default_enabled")]
    pub candidate_number_selection: bool,
    #[serde(default = "default_muhenkan_action")]
    pub muhenkan_action: String,
    #[serde(default = "default_symbol_input_style")]
    pub symbol_input_style: String,
    #[serde(default = "default_keyboard_layout")]
    pub keyboard_layout: String,
    #[serde(default = "default_max_candidates")]
    pub max_candidates: usize,
}

impl Default for ConversionConfig {
    fn default() -> Self {
        ConversionConfig {
            live_conversion: false,
            prediction: default_enabled(),
            typo_correction: default_enabled(),
            dynamic_candidates: default_enabled(),
            input_style: default_input_style(),
            custom_input_table_path: String::new(),
            candidate_number_selection: default_enabled(),
            muhenkan_action: default_muhenkan_action(),
            symbol_input_style: default_symbol_input_style(),
            keyboard_layout: default_keyboard_layout(),
            max_candidates: default_max_candidates(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AppearanceConfig {
    #[serde(default = "default_background_color")]
    pub background_color: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_text_color")]
    pub text_color: String,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default)]
    pub custom_css_enabled: bool,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        AppearanceConfig {
            background_color: default_background_color(),
            accent_color: default_accent_color(),
            text_color: default_text_color(),
            custom_css: String::new(),
            custom_css_enabled: false,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AppConfig {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub zenzai: ZenzaiConfig,
    #[serde(default)]
    pub magic_conversion: MagicConversionConfig,
    #[serde(default)]
    pub learning: LearningConfig,
    #[serde(default)]
    pub conversion: ConversionConfig,
    #[serde(default)]
    pub appearance: AppearanceConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            version: default_version(),
            zenzai: ZenzaiConfig::default(),
            magic_conversion: MagicConversionConfig::default(),
            learning: LearningConfig::default(),
            conversion: ConversionConfig::default(),
            appearance: AppearanceConfig::default(),
        }
    }
}

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_muhenkan_action() -> String {
    "kana_cycle".to_string()
}

fn default_zenzai_backend() -> String {
    "cpu".to_string()
}

fn default_zenzai_inference_limit() -> usize {
    2
}

fn default_zenzai_timeout_ms() -> u64 {
    1500
}

fn default_zenzai_prediction_token_limit() -> usize {
    32
}

fn default_magic_conversion_timeout_ms() -> u64 {
    1500
}

fn default_enabled() -> bool {
    true
}

fn default_input_style() -> String {
    "default".to_string()
}

fn default_symbol_input_style() -> String {
    "japanese".to_string()
}

fn default_keyboard_layout() -> String {
    "system".to_string()
}

fn default_max_candidates() -> usize {
    16
}

fn default_background_color() -> String {
    "#FFFFFF".to_string()
}

fn default_accent_color() -> String {
    "#2CB5FF".to_string()
}

fn default_text_color() -> String {
    "#000000".to_string()
}

impl AppConfig {
    pub fn try_write(&self) -> std::io::Result<()> {
        let config_path = get_config_root().join(SETTINGS_FILENAME);
        let config_str = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(get_config_root())?;
        std::fs::write(config_path, config_str)
    }

    pub fn write(&self) {
        if let Err(error) = self.try_write() {
            eprintln!("Failed to save settings: {error}");
        }
    }

    pub fn read() -> Self {
        let config_path = get_config_root().join(SETTINGS_FILENAME);
        if !config_path.exists() {
            return AppConfig::default();
        }
        let Ok(config_str) = std::fs::read_to_string(config_path) else {
            return AppConfig::default();
        };
        parse_config_or_default(&config_str)
    }

    /// Keystroke paths call this: it re-reads the file at most every `CONFIG_RECHECK`.
    /// Reading unconditionally (~150µs) also catches rewrites that keep the timestamp and size.
    pub fn read_cached() -> Self {
        use std::time::Instant;
        static CACHE: std::sync::Mutex<Option<(Instant, AppConfig)>> = std::sync::Mutex::new(None);
        let mut cache = CACHE.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((read, config)) = cache.as_ref() {
            if read.elapsed() < CONFIG_RECHECK {
                return config.clone();
            }
        }
        let config = AppConfig::read();
        *cache = Some((Instant::now(), config.clone()));
        config
    }

    pub fn new() -> Self {
        let config_path = get_config_root();
        let _ = std::fs::create_dir_all(&config_path);
        let config = AppConfig::read();
        config.write();
        config
    }
}

fn parse_config_or_default(config_str: &str) -> AppConfig {
    serde_json::from_str(config_str).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine and its clients derive the same per-session pipe and accept each other.
    #[tokio::test]
    async fn pipe_server_in_this_session_is_accepted() {
        use std::os::windows::io::AsRawHandle as _;
        use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
        let name = pipe_path(&format!("azookey_session_test_{}", std::process::id()));
        assert!(name.ends_with(&format!("-{}", current_session_id())));
        let _server = ServerOptions::new().create(&name).unwrap();
        let client = ClientOptions::new().open(&name).unwrap();
        verify_pipe_server(client.as_raw_handle()).unwrap();
    }

    #[test]
    fn cached_config_follows_file_changes() {
        let root = std::env::temp_dir().join(format!("azookey-cache-{}", std::process::id()));
        std::env::set_var("APPDATA", &root);
        std::fs::create_dir_all(root.join("Azookey")).unwrap();
        let settings = root.join("Azookey").join(SETTINGS_FILENAME);
        let settle = || std::thread::sleep(CONFIG_RECHECK + std::time::Duration::from_millis(50));
        std::fs::write(&settings, r#"{"conversion":{"live_conversion":true}}"#).unwrap();
        assert!(AppConfig::read_cached().conversion.live_conversion);
        std::fs::write(&settings, r#"{"conversion":{"live_conversion":false}}"#).unwrap();
        settle();
        assert!(!AppConfig::read_cached().conversion.live_conversion);
        // Same size as the previous file, as when an editor rewrites a flag within one tick.
        std::fs::write(&settings, r#"{"conversion":{"live_conversion":true}} "#).unwrap();
        settle();
        assert!(AppConfig::read_cached().conversion.live_conversion);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn config_parse_falls_back_on_invalid_json() {
        let config = parse_config_or_default("{invalid");
        assert_eq!(config.version, default_version());
        assert!(!config.conversion.live_conversion);
    }

    #[test]
    fn config_parse_migrates_missing_fields_with_defaults() {
        let legacy: ConversionConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.muhenkan_action, "kana_cycle");
        let latin: ConversionConfig =
            serde_json::from_str(r#"{"muhenkan_action":"latin"}"#).unwrap();
        assert_eq!(latin.muhenkan_action, "latin");
        let config = parse_config_or_default(r#"{"version":"old","conversion":{}}"#);
        assert_eq!(config.version, "old");
        assert!(!config.conversion.live_conversion);
        assert!(config.conversion.prediction);
        assert_eq!(config.conversion.input_style, "default");
        assert_eq!(config.conversion.keyboard_layout, "system");
        assert!(!config.zenzai.prediction);
    }
}
