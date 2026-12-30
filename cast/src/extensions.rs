use std::{fs, path::Path, process::Command};

pub struct Extension {
    pub name: &'static str,
    pub disclosure: &'static str,
    folder: &'static str,
    version: &'static str,
    package: (&'static str, &'static str),
}

pub const EXTENSIONS: [Extension; 2] = [
    Extension {
        name: "Dark Reader",
        disclosure: "Applies a dark theme to websites. It can read and change pages across the TV browser, including sign-in forms. Some sites may display incorrectly.",
        folder: "dark-reader",
        version: "4.9.138",
        package: ("https://github.com/darkreader/darkreader/releases/download/v4.9.138/darkreader-chrome-mv3.zip","78670b6509aa75776e21d85d9587cb8e9c77450df98dc17d46f05e4c2ed1ab19"),
    },
    Extension {
        name: "SponsorBlock",
        disclosure: "Skips community-marked sponsor segments on YouTube. It can read YouTube pages and contacts SponsorBlock to look up segments. Coverage varies. It does not remove YouTube ads.",
        folder: "sponsorblock",
        version: "6.1.7",
        package: ("https://github.com/ajayyy/SponsorBlock/releases/download/6.1.7/ChromeExtension.zip","7c8e3dc8b5e560b480ae8efdf28f4f1101fce0cc32434562a336a89e4962eda3"),
    },
];

impl Extension {
    pub fn enabled(&self, root: &Path) -> bool {
        root.join(format!("{}.enabled", self.folder)).is_file()
    }
    fn path(&self, root: &Path) -> std::path::PathBuf {
        root.join(format!("{}-{}", self.folder, self.version))
    }
    pub fn configure(&self, root: &Path, on: bool) -> Result<(), Box<dyn std::error::Error>> {
        let setting = root.join(format!("{}.enabled", self.folder));
        if !on {
            fs::remove_file(setting)?;
            return Ok(());
        }
        fs::create_dir_all(root)?;
        let target = self.path(root);
        if target.to_str().is_none_or(|s| s.contains(',')) {
            return Err("Unsupported TV folder name".into());
        }
        if !target.exists() {
            let unpacked = crate::setup::unpack(root, self.package, false)?;
            let manifest: serde_json::Value =
                serde_json::from_slice(&fs::read(unpacked.path().join("files/manifest.json"))?)?;
            if manifest["manifest_version"] != 3 || manifest["version"] != self.version {
                return Err("Unexpected extension package".into());
            }
            fs::rename(unpacked.path().join("files"), &target)?;
        }
        if !target.join("manifest.json").is_file() {
            return Err("Extension files missing".into());
        }
        fs::write(setting, self.version)?;
        Ok(())
    }
}

pub(crate) fn apply(cmd: &mut Command, root: &Path) -> Result<(), String> {
    let mut paths = Vec::new();
    for ext in &EXTENSIONS {
        if !ext.enabled(root) {
            continue;
        }
        let path = ext.path(root);
        if !path.join("manifest.json").is_file() || path.to_str().is_none_or(|s| s.contains(',')) {
            return Err(format!(
                "Disable and re-enable {} in TV extensions.",
                ext.name
            ));
        }
        paths.push(path.to_string_lossy().into_owned());
    }
    if !paths.is_empty() {
        cmd.arg(format!("--load-extension={}", paths.join(",")));
    }
    Ok(())
}
