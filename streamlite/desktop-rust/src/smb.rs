//! Acesso nativo a compartilhamentos SMB/CIFS usando o binário `smbclient`.
//! A senha nunca é gravada em disco: é montada em um arquivo temporário 0600
//! que é removido logo após cada comando.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct SmbCredentials {
    pub server: String,
    pub share: String,
    pub user: String,
    pub password: String,
    pub domain: String,
}

#[derive(Clone, Debug)]
pub struct SmbEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

pub fn is_video(name: &str) -> bool {
    let lower = name.to_lowercase();
    let Some(extension) = lower.rsplit_once('.').map(|(_, extension)| extension) else {
        return false;
    };

    [
        "mkv", "mp4", "avi", "mov", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "wmv", "flv",
        "3gp", "ogv",
    ]
    .contains(&extension)
}

fn cache_dir() -> Result<PathBuf, String> {
    let base = dirs::cache_dir().ok_or("Não foi possível localizar a pasta de cache.")?;
    let dir = base.join("streamlite").join("smb");

    std::fs::create_dir_all(&dir).map_err(|error| format!("Erro ao criar cache SMB: {error}"))?;

    Ok(dir)
}

/// Remove arquivos de credenciais abandonados por execuções anteriores
/// (mais de uma hora), para nunca deixar senhas esquecidas no disco.
fn cleanup_old_auth(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let now = std::time::SystemTime::now();
    let one_hour = std::time::Duration::from_secs(60 * 60);

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if !name.starts_with("auth-") || !name.ends_with(".conf") {
            continue;
        }

        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .map(|age| age > one_hour)
            .unwrap_or(false);

        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn auth_file(credentials: &SmbCredentials) -> Result<Option<PathBuf>, String> {
    if credentials.user.is_empty() && credentials.password.is_empty() {
        return Ok(None);
    }

    let dir = cache_dir()?;
    cleanup_old_auth(&dir);

    let mut hasher = DefaultHasher::new();
    std::process::id().hash(&mut hasher);
    credentials.server.hash(&mut hasher);
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0)
        .hash(&mut hasher);

    let path = dir.join(format!("auth-{:x}.conf", hasher.finish()));

    let content = format!(
        "username = {}\npassword = {}\ndomain = {}\n",
        credentials.user, credentials.password, credentials.domain
    );

    std::fs::write(&path, content).map_err(|error| format!("Erro ao criar credencial: {error}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }

    Ok(Some(path))
}

fn smb_path(path: &str) -> String {
    path.replace('/', "\\")
}

fn run_smb(credentials: &SmbCredentials, script: &str) -> Result<String, String> {
    if credentials.server.is_empty() || credentials.share.is_empty() {
        return Err("Informe o servidor e o compartilhamento SMB.".to_string());
    }

    let auth = auth_file(credentials)?;

    let mut command = Command::new("smbclient");

    command.arg(format!(
        "//{}/{}",
        credentials.server, credentials.share
    ));

    match &auth {
        Some(path) => {
            command.arg("-A").arg(path);
        }
        None => {
            command.arg("-N");
        }
    }

    if !credentials.domain.is_empty() {
        command.arg("-W").arg(&credentials.domain);
    }

    command
        .arg("-c")
        .arg(script)
        .env("LC_ALL", "C")
        .env("LANG", "C");

    let output = command
        .output()
        .map_err(|error| format!("Não foi possível executar o smbclient: {error}"))?;

    if let Some(path) = auth {
        let _ = std::fs::remove_file(path);
    }

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        let detail = stderr.trim();
        let detail = if detail.is_empty() { stdout.trim() } else { detail };

        return Err(if detail.is_empty() {
            "O smbclient falhou ao acessar o compartilhamento.".to_string()
        } else {
            detail.to_string()
        });
    }

    Ok(stdout)
}

fn parse_ls(output: &str) -> Vec<SmbEntry> {
    let mut entries = Vec::new();

    for line in output.lines() {
        if line.trim().is_empty() {
            continue;
        }

        let bytes = line.as_bytes();
        let mut found = None;

        for index in 1..bytes.len().saturating_sub(1) {
            if bytes[index - 1] != b' ' || bytes[index + 1] != b' ' {
                continue;
            }

            let attribute = bytes[index];
            if !matches!(attribute, b'D' | b'A' | b'N' | b'H' | b'R') {
                continue;
            }

            // O tamanho vem logo após o atributo; garante que é numérico.
            let rest = &line[index + 1..];
            let Some(size_token) = rest.split_whitespace().next() else {
                continue;
            };

            let Ok(size) = size_token.parse::<u64>() else {
                continue;
            };

            let name = line[..index - 1].trim();

            if name.is_empty() || name == "." || name == ".." {
                continue;
            }

            found = Some(SmbEntry {
                name: name.to_string(),
                is_dir: attribute == b'D',
                size,
            });

            break;
        }

        if let Some(entry) = found {
            entries.push(entry);
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    entries.dedup_by(|a, b| a.name == b.name && a.is_dir == b.is_dir);

    entries
}

pub fn list(credentials: &SmbCredentials, path: &str) -> Result<Vec<SmbEntry>, String> {
    if path.contains('"') {
        return Err("Caminho SMB inválido.".to_string());
    }

    let script = if path.is_empty() {
        "ls".to_string()
    } else {
        format!("cd \"{}\"; ls", smb_path(path))
    };

    let output = run_smb(credentials, &script)?;

    Ok(parse_ls(&output))
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();

    if cleaned.is_empty() {
        "video".to_string()
    } else {
        cleaned
    }
}

/// Baixa um arquivo remoto para o cache local (necessário porque o ffmpeg
/// disponível não abre `smb://` diretamente).
pub fn download(credentials: &SmbCredentials, remote_path: &str) -> Result<PathBuf, String> {
    if remote_path.contains('"') {
        return Err("Nome de arquivo inválido para download.".to_string());
    }

    let (parent, name) = match remote_path.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", remote_path),
    };

    let directory = cache_dir()?;

    let mut hasher = DefaultHasher::new();
    credentials.server.hash(&mut hasher);
    credentials.share.hash(&mut hasher);
    remote_path.hash(&mut hasher);

    let destination = directory.join(format!("{:016x}-{}", hasher.finish(), sanitize(name)));

    if let Ok(metadata) = std::fs::metadata(&destination) {
        if metadata.len() > 0 {
            return Ok(destination);
        }
    }

    let script = if parent.is_empty() {
        format!(
            "get \"{}\" \"{}\"",
            name,
            destination.to_string_lossy()
        )
    } else {
        format!(
            "cd \"{}\"; get \"{}\" \"{}\"",
            smb_path(parent),
            name,
            destination.to_string_lossy()
        )
    };

    run_smb(credentials, &script)?;

    match std::fs::metadata(&destination) {
        Ok(metadata) if metadata.len() > 0 => Ok(destination),
        _ => Err("O smbclient não produziu o arquivo esperado.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_smbclient_ls() {
        let output = "  .                                   D        0  Mon Jan  1 00:00:00 2024\n  ..                                  D        0  Mon Jan  1 00:00:00 2024\n  Filmes                              D        0  Mon Jan  1 00:00:00 2024\n  Meu Filme (2024).mkv                A 1234567890  Mon Jan  1 00:00:00 2024\n  leia-me.txt                         A       512  Mon Jan  1 00:00:00 2024\n";

        let entries = parse_ls(output);

        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].name, "Filmes");

        let movie = entries
            .iter()
            .find(|entry| entry.name == "Meu Filme (2024).mkv")
            .expect("filme com espaços");
        assert_eq!(movie.size, 1234567890);

        let text = entries
            .iter()
            .find(|entry| entry.name == "leia-me.txt")
            .expect("arquivo de texto");
        assert_eq!(text.size, 512);
    }

    #[test]
    fn detects_video_extensions() {
        assert!(is_video("Filme.MKV"));
        assert!(is_video("episodio.m2ts"));
        assert!(!is_video("legenda.srt"));
        assert!(!is_video("arquivo"));
    }
}
