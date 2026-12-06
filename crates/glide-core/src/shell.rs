//! Shell integration: start the user's shell with Glide's hooks installed.
//!
//! Only zsh is supported so far. Other shells run in raw mode.

use std::io;
use std::path::{Path, PathBuf};

use crate::pty::{default_shell, PtyConfig};

const ZSH_FILES: &[(&str, &str)] = &[
    (".zshenv", include_str!("../shell/zsh/.zshenv")),
    (".zprofile", include_str!("../shell/zsh/.zprofile")),
    (".zshrc", include_str!("../shell/zsh/.zshrc")),
    ("glide.zsh", include_str!("../shell/zsh/glide.zsh")),
];

/// Whether `program` (or the default shell) is one Glide can integrate with.
pub fn supports_integration(program: Option<&str>) -> bool {
    shell_name(program.map(str::to_owned).unwrap_or_else(default_shell).as_str()) == "zsh"
}

fn shell_name(program: &str) -> &str {
    Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program)
}

/// Prepare `config` so the shell loads Glide's integration. Returns `false`
/// (and leaves `config` alone) when the shell is not supported.
pub fn install(config: &mut PtyConfig) -> io::Result<bool> {
    if !supports_integration(config.program.as_deref()) {
        return Ok(false);
    }
    let dir = write_zsh_files(&integration_dir())?;
    let dir = dir.to_string_lossy().into_owned();
    if let Ok(user) = std::env::var("ZDOTDIR") {
        config.env.push(("GLIDE_USER_ZDOTDIR".into(), user));
    }
    config.env.push(("ZDOTDIR".into(), dir.clone()));
    config.env.push(("GLIDE_INTEGRATION_DIR".into(), dir));
    Ok(true)
}

fn integration_dir() -> PathBuf {
    std::env::temp_dir().join(format!("glide-shell-{}", env!("CARGO_PKG_VERSION"))).join("zsh")
}

/// Write the zsh bootstrap files into `dir`. Each file is written to a
/// temporary name and renamed, so a shell starting at the same moment never
/// reads a half-written file.
fn write_zsh_files(dir: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for (name, contents) in ZSH_FILES {
        let tmp = dir.join(format!("{name}.{}.tmp", std::process::id()));
        std::fs::write(&tmp, contents)?;
        std::fs::rename(&tmp, dir.join(name))?;
    }
    Ok(dir.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_zsh() {
        assert!(supports_integration(Some("/bin/zsh")));
        assert!(supports_integration(Some("zsh")));
        assert!(!supports_integration(Some("/bin/bash")));
        assert!(!supports_integration(Some("/usr/local/bin/fish")));
    }

    #[test]
    fn install_sets_zdotdir() {
        let mut config = PtyConfig { program: Some("/bin/zsh".into()), ..Default::default() };
        assert!(install(&mut config).unwrap());
        let zdotdir = &config.env.iter().find(|(k, _)| k == "ZDOTDIR").unwrap().1;
        for (name, _) in ZSH_FILES {
            assert!(Path::new(zdotdir).join(name).is_file(), "{name}");
        }
    }

    #[test]
    fn install_skips_bash() {
        let mut config = PtyConfig { program: Some("/bin/bash".into()), ..Default::default() };
        assert!(!install(&mut config).unwrap());
        assert!(config.env.is_empty());
    }
}
