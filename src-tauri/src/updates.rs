use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{
    ipc::Channel,
    utils::{config::BundleType, platform::bundle_type},
    AppHandle,
};
use tauri_plugin_updater::UpdaterExt;

const REPO: &str = "https://github.com/Hubertoink/dashbo/releases/download";
const LATEST: &str = "https://api.github.com/repos/Hubertoink/dashbo/releases/latest";
static INSTALLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static CANCEL_DOWNLOAD: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>> =
    std::sync::Mutex::new(None);

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    current: String,
    latest: String,
    available: bool,
    newer: bool,
}

fn package(version: &Version, bundle: Option<BundleType>) -> Option<String> {
    let suffix = match bundle? {
        BundleType::Nsis => "x64-setup.exe",
        BundleType::Deb => "amd64.deb",
        BundleType::AppImage => "amd64.AppImage",
        _ => return None,
    };
    Some(format!("Dashbohub_{version}_{suffix}"))
}

fn version(release: &Release) -> Result<Version, String> {
    let value = release
        .tag_name
        .strip_prefix('v')
        .and_then(|s| Version::parse(s).ok())
        .filter(|v| v.pre.is_empty() && v.build.is_empty());
    value
        .filter(|_| !release.draft && !release.prerelease)
        .ok_or_else(|| "GitHub hat keine gültige stabile Version gemeldet.".into())
}

fn inspect(
    current: &Version,
    release: &Release,
    bundle: Option<BundleType>,
) -> Result<Check, String> {
    let latest = version(release)?;
    let newer = latest > *current;
    let contains = |name: &str| release.assets.iter().any(|a| a.name == name);
    let available =
        newer && contains("latest.json") && package(&latest, bundle).is_some_and(|p| contains(&p));
    Ok(Check {
        current: current.to_string(),
        latest: latest.to_string(),
        available,
        newer,
    })
}

async fn latest() -> Result<Release, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Dashbohub/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(18))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(LATEST)
        .send()
        .await
        .map_err(|_| "GitHub ist zurzeit nicht erreichbar.")?;
    if !response.status().is_success() {
        return Err(format!(
            "Die Versionsprüfung ist zurzeit nicht verfügbar (HTTP {}).",
            response.status().as_u16()
        ));
    }
    response
        .json()
        .await
        .map_err(|_| "Die Versionsinformationen konnten nicht gelesen werden.".into())
}

#[tauri::command]
pub async fn check_desktop_update(app: AppHandle) -> Result<Check, String> {
    inspect(&app.package_info().version, &latest().await?, bundle_type())
}

#[derive(Clone, Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum Progress {
    Download { percent: Option<u64> },
    Installing,
}

#[tauri::command]
pub fn cancel_desktop_update() -> Result<(), String> {
    if let Some(tx) = CANCEL_DOWNLOAD.lock().map_err(|e| e.to_string())?.take() {
        let _ = tx.send(());
    }
    Ok(())
}

#[tauri::command]
pub async fn install_desktop_update(
    app: AppHandle,
    expected: String,
    progress: Channel<Progress>,
) -> Result<(), String> {
    // Keep a single install in flight, including while Linux asks for OS authorization.
    let _guard = INSTALLING
        .try_lock()
        .map_err(|_| "Ein Update läuft bereits.")?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    *CANCEL_DOWNLOAD.lock().map_err(|e| e.to_string())? = Some(tx);
    let _ = progress.send(Progress::Download { percent: None });
    let download = tokio::select! {
        biased;
        _ = rx => Err("Download abgebrochen.".into()),
        result = download_package(&app, expected, &progress) => result,
    };
    CANCEL_DOWNLOAD.lock().map_err(|e| e.to_string())?.take();
    let (update, bytes) = download?;
    let _ = progress.send(Progress::Installing);
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Das Update konnte nicht installiert werden. {e}"))?;
    #[cfg(target_os = "linux")]
    app.request_restart();
    Ok(())
}

async fn download_package(
    app: &AppHandle,
    expected: String,
    progress: &Channel<Progress>,
) -> Result<(tauri_plugin_updater::Update, Vec<u8>), String> {
    let release = latest().await?;
    let info = inspect(&app.package_info().version, &release, bundle_type())?;
    if !info.available || info.latest != expected {
        return Err("Das Updateangebot hat sich geändert. Bitte suche erneut.".into());
    }
    let root = format!("{REPO}/{}", release.tag_name);
    let filename = package(&version(&release)?, bundle_type())
        .ok_or("Dieses Paket kann nicht aktualisiert werden.")?;
    let updater = app
        .updater_builder()
        .endpoints(vec![format!("{root}/latest.json")
            .parse()
            .map_err(|_| "Ungültige Release-Adresse.")?])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;
    let mut update = updater
        .check()
        .await
        .map_err(|_| {
            "Die Updateinformationen für diese Installation konnten nicht geladen werden."
        })?
        .ok_or("Das Update ist nicht mehr verfügbar.")?;
    if update.version != expected || update.download_url.as_str() != format!("{root}/{filename}") {
        return Err("Updatepaket und veröffentlichte Version stimmen nicht überein.".into());
    }
    update.timeout = Some(Duration::from_secs(1800));
    let mut received = 0u64;
    let mut last_percent = None;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let percent = total
                    .filter(|n| *n > 0)
                    .map(|n| (received.saturating_mul(100) / n).min(100));
                if percent != last_percent {
                    last_percent = percent;
                    let _ = progress.send(Progress::Download { percent });
                }
            },
            || {},
        )
        .await
        .map_err(|e| format!("Das Update konnte nicht heruntergeladen oder geprüft werden. {e}"))?;
    Ok((update, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a signed installer and latest.json in DASHBO_SIGNED_PACKAGE_DIR"]
    fn signed_release_accepts_only_the_original_bytes_and_version() {
        let directory =
            std::path::PathBuf::from(std::env::var_os("DASHBO_SIGNED_PACKAGE_DIR").unwrap());
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(directory.join("latest.json")).unwrap()).unwrap();
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), config["plugins"]["updater"].clone());
        let app = tauri::test::mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .unwrap();
        for (target, asset) in manifest["platforms"].as_object().unwrap() {
            let updater = app.updater_builder().target(target).build().unwrap();
            let update = updater.restore_update(manifest.clone()).unwrap().unwrap();
            let name = asset["url"].as_str().unwrap().rsplit('/').next().unwrap();
            let mut bytes = std::fs::read(directory.join(name)).unwrap();
            update.verify(&bytes).unwrap();
            let mut renamed = manifest.clone();
            renamed["version"] = serde_json::json!("99.0.0");
            assert!(updater
                .restore_update(renamed)
                .unwrap()
                .unwrap()
                .verify(&bytes)
                .is_err());
            bytes[0] ^= 1;
            assert!(update.verify(&bytes).is_err());
        }
    }

    #[test]
    fn only_a_new_stable_release_with_manifest_and_matching_installer_is_offered() {
        let current = Version::new(0, 2, 9);
        let mut r = Release {
            tag_name: "v0.2.10".into(),
            draft: false,
            prerelease: false,
            assets: ["Dashbohub_0.2.10_x64-setup.exe", "latest.json"]
                .map(|s| Asset { name: s.into() })
                .into(),
        };
        assert!(
            inspect(&current, &r, Some(BundleType::Nsis))
                .unwrap()
                .available
        );
        assert!(
            !inspect(&current, &r, Some(BundleType::Deb))
                .unwrap()
                .available
        );
        assert!(
            !inspect(&Version::new(0, 2, 10), &r, Some(BundleType::Nsis))
                .unwrap()
                .newer
        );
        assert!(
            !inspect(&Version::new(1, 0, 0), &r, Some(BundleType::Nsis))
                .unwrap()
                .available
        );
        r.assets.pop();
        assert!(
            !inspect(&current, &r, Some(BundleType::Nsis))
                .unwrap()
                .available
        );
        for tag in ["v0.2.11-rc.1", "v0.2.11/other", "0.2.11"] {
            r.tag_name = tag.into();
            assert!(version(&r).is_err());
        }
    }
}
