//! Where evidence's artifacts go, as a live check's screenshots: a store that keeps a file and gives a
//! link pinned to its content, which the evidence's detail names beside the file's digest. The ledger
//! holds the digest and the link, never the file.
//!
//! ```toml
//! [live.artifacts]
//! store = "git"                                # "git", "github", "dir" or "command"
//! repo = "git@forge.example.org:team/evidence.git"   # git: any URL or path git can push to
//! branch = "evidence/{yyyy}-{mm}"              # one branch a month
//! path = "{digest}/{name}"                     # the default: content-addressed, so a path is its content
//! link = "https://forge.example.org/team/evidence/blob/{commit}/{path}"
//! ```
//!
//! - **git** pushes a commit with the file to the branch, through a bare cache of its own; a push that
//!   lost a race fetches and tries again. The link names the commit, so it is pinned twice over: by the
//!   commit and by the digest in the path.
//! - **github** commits through a forge's contents API (`api`, `repo` as `owner/name`, `token_env`),
//!   making the branch from `from` when it doesn't exist yet.
//! - **dir** copies the file under `dir`; the link is `file://` unless `link` says otherwise.
//! - **command** runs a team's own command with the file, which prints the link.
//!
//! Templates take `{digest}` (hex), `{short}` (its first 12), `{name}`, `{yyyy}`, `{mm}`, `{dd}`, and for
//! links `{path}`, `{branch}`, `{commit}`, `{repo}` and `{dir}`.

use client::{Error, Result};
use ratchet_http::{Http, Request};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// A file kept, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    /// Its file name.
    pub name: String,
    /// `sha256:<hex>` of its bytes.
    pub digest: String,
    /// Its size.
    pub bytes: u64,
    /// Its path in the store.
    pub path: String,
    /// A link pinned to its content.
    pub link: String,
}

impl Artifact {
    /// As the evidence's detail names it.
    pub fn json(&self) -> Json {
        json!({ "name": self.name, "digest": self.digest, "bytes": self.bytes, "link": self.link })
    }
}

/// A store.
pub enum Store {
    /// A local directory.
    Dir {
        /// Where.
        dir: PathBuf,
        /// The path template.
        path: String,
        /// The link template.
        link: Option<String>,
    },
    /// A git repository, pushed to.
    Git {
        /// Its URL or path.
        repo: String,
        /// The branch template.
        branch: String,
        /// The path template.
        path: String,
        /// The link template.
        link: Option<String>,
        /// The commits' author, as `Name <email>`.
        author: String,
        /// The bare cache it commits in.
        cache: PathBuf,
        /// The environment git runs with.
        env: BTreeMap<String, String>,
    },
    /// A forge's contents API.
    Forge {
        /// The API's base, as `https://api.github.com`.
        api: String,
        /// `owner/name`.
        repo: String,
        /// The branch template.
        branch: String,
        /// The branch a new one starts from.
        from: String,
        /// The path template.
        path: String,
        /// The link template.
        link: String,
        /// The token, if any.
        token: Option<String>,
        /// The client.
        http: Arc<dyn Http>,
    },
    /// A team's command.
    Command {
        /// Its arguments, with templates.
        argv: Vec<String>,
        /// Where it runs.
        root: PathBuf,
        /// Its environment.
        env: BTreeMap<String, String>,
    },
}

/// Today as `(yyyy, mm, dd)`, from the system clock, in UTC.
pub fn today() -> (i64, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    civil(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The civil date of a day count since 1970 (Howard Hinnant's `civil_from_days`).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

/// Fills a template's `{name}`s.
pub fn fill(template: &str, vars: &BTreeMap<&str, String>) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Standard base64, padded.
pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3).saturating_mul(4));
    for chunk in data.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(
                    A.get(((n >> shift) & 63) as usize).copied().unwrap_or(b'='),
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A file name safe in a path: its last component, with anything but letters, digits, `.`, `-` and `_`
/// as `_`.
pub fn safe_name(path: &Path) -> String {
    let n: String = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    if n.is_empty() || n.starts_with('.') {
        format!("file{n}")
    } else {
        n
    }
}

fn str_of(t: &Json, k: &str) -> Option<String> {
    t.get(k).and_then(Json::as_str).map(str::to_string)
}

fn cache_dir(t: &Json, env: &BTreeMap<String, String>) -> Result<PathBuf> {
    let var = |k: &str| env.get(k).filter(|v| !v.is_empty()).cloned();
    if let Some(d) = var("RATCHET_ARTIFACTS_CACHE").or_else(|| str_of(t, "cache")) {
        return Ok(PathBuf::from(d));
    }
    if cfg!(windows)
        && let Some(d) = var("LOCALAPPDATA")
    {
        return Ok(Path::new(&d).join("ratchet").join("artifacts"));
    }
    if let Some(d) = var("XDG_STATE_HOME") {
        return Ok(Path::new(&d).join("ratchet").join("artifacts"));
    }
    if let Some(h) = var("HOME") {
        return Ok(Path::new(&h).join(".local/state/ratchet/artifacts"));
    }
    Err(Error::new(
        "no directory for the artifact cache: set RATCHET_ARTIFACTS_CACHE, or HOME",
    ))
}

impl Store {
    /// The store `[live.artifacts]` names, if any.
    pub fn from_config(
        t: &Json,
        env: &BTreeMap<String, String>,
        root: &Path,
        http: Arc<dyn Http>,
    ) -> Result<Option<Store>> {
        let Some(kind) = str_of(t, "store") else {
            return Ok(None);
        };
        let path = str_of(t, "path").unwrap_or_else(|| "{digest}/{name}".into());
        let branch = str_of(t, "branch").unwrap_or_else(|| "artifacts/{yyyy}-{mm}".into());
        let need = |k: &str| {
            str_of(t, k).ok_or_else(|| {
                Error::new(format!("[live.artifacts] store = \"{kind}\" needs `{k}`"))
            })
        };
        let rel = |p: String| {
            let pb = PathBuf::from(&p);
            if pb.is_relative() { root.join(pb) } else { pb }
        };
        Ok(Some(match kind.as_str() {
            "dir" => Store::Dir {
                dir: rel(need("dir")?),
                path,
                link: str_of(t, "link"),
            },
            "git" => {
                let repo = need("repo")?;
                let repo = if Path::new(&repo).is_relative() && root.join(&repo).exists() {
                    root.join(&repo).display().to_string()
                } else {
                    repo
                };
                let cache = cache_dir(t, env)?.join(
                    client::hmac::content_digest(repo.as_bytes())
                        .trim_start_matches("sha256:")
                        .get(..16)
                        .unwrap_or("repo"),
                );
                Store::Git {
                    repo,
                    branch,
                    path,
                    link: str_of(t, "link"),
                    author: str_of(t, "author")
                        .unwrap_or_else(|| "ratchet <ratchet@localhost>".into()),
                    cache,
                    env: env.clone(),
                }
            }
            "github" => {
                let repo = need("repo")?;
                let web = str_of(t, "web").unwrap_or_else(|| "https://github.com".into());
                let token_env = str_of(t, "token_env").unwrap_or_else(|| "GITHUB_TOKEN".into());
                Store::Forge {
                    api: str_of(t, "api").unwrap_or_else(|| "https://api.github.com".into()),
                    link: str_of(t, "link")
                        .unwrap_or_else(|| format!("{web}/{{repo}}/blob/{{commit}}/{{path}}")),
                    repo,
                    branch,
                    from: str_of(t, "from").unwrap_or_else(|| "main".into()),
                    path,
                    token: env.get(&token_env).filter(|v| !v.is_empty()).cloned(),
                    http,
                }
            }
            "command" => Store::Command {
                argv: t
                    .get("command")
                    .and_then(ratchet_gate::config::argv)
                    .ok_or_else(|| {
                        Error::new("[live.artifacts] store = \"command\" needs `command`")
                    })?,
                root: root.to_path_buf(),
                env: env.clone(),
            },
            other => {
                return Err(Error::new(format!(
                    "[live.artifacts] store `{other}`: git, github, dir or command"
                )));
            }
        }))
    }

    /// Keeps a file, and gives where.
    pub fn put(&self, file: &Path) -> Result<Artifact> {
        let data = std::fs::read(file)
            .map_err(|e| Error::new(format!("can't read {}: {e}", file.display())))?;
        let digest = client::hmac::content_digest(&data);
        let hex = digest.trim_start_matches("sha256:").to_string();
        let name = safe_name(file);
        let (y, m, d) = today();
        let mut vars: BTreeMap<&str, String> = BTreeMap::new();
        vars.insert("digest", hex.clone());
        vars.insert("short", hex.get(..12).unwrap_or(&hex).to_string());
        vars.insert("name", name.clone());
        vars.insert("yyyy", format!("{y:04}"));
        vars.insert("mm", format!("{m:02}"));
        vars.insert("dd", format!("{d:02}"));
        let path_of = |t: &str, vars: &BTreeMap<&str, String>| -> Result<String> {
            let p = fill(t, vars);
            if p.is_empty()
                || p.starts_with('/')
                || p.split('/').any(|c| c.is_empty() || c == "." || c == "..")
            {
                return Err(Error::new(format!("`{p}` isn't a path in a store")));
            }
            Ok(p)
        };
        let bytes = u64::try_from(data.len()).unwrap_or(u64::MAX);
        let link = match self {
            Store::Dir { dir, path, link } => {
                let p = path_of(path, &vars)?;
                let to = dir.join(&p);
                if let Some(parent) = to.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&to, &data)?;
                vars.insert("path", p.clone());
                vars.insert("dir", dir.display().to_string());
                let link = link
                    .as_deref()
                    .map_or_else(|| format!("file://{}", to.display()), |l| fill(l, &vars));
                return Ok(Artifact {
                    name,
                    digest,
                    bytes,
                    path: p,
                    link,
                });
            }
            Store::Git {
                repo,
                branch,
                path,
                link,
                author,
                cache,
                env,
            } => {
                let p = path_of(path, &vars)?;
                let b = fill(branch, &vars);
                let commit = git_put(cache, repo, &b, &p, file, author, env)?;
                vars.insert("path", p.clone());
                vars.insert("branch", b);
                vars.insert("commit", commit.clone());
                vars.insert("repo", repo.clone());
                let link = link
                    .as_deref()
                    .map_or_else(|| format!("{repo}@{commit}:{p}"), |l| fill(l, &vars));
                return Ok(Artifact {
                    name,
                    digest,
                    bytes,
                    path: p,
                    link,
                });
            }
            Store::Forge {
                api,
                repo,
                branch,
                from,
                path,
                link,
                token,
                http,
            } => {
                let p = path_of(path, &vars)?;
                let b = fill(branch, &vars);
                let commit = forge_put(&**http, api, repo, &b, from, &p, &data, token.as_deref())?;
                vars.insert("path", p.clone());
                vars.insert("branch", b);
                vars.insert("commit", commit);
                vars.insert("repo", repo.clone());
                let link = fill(link, &vars);
                return Ok(Artifact {
                    name,
                    digest,
                    bytes,
                    path: p,
                    link,
                });
            }
            Store::Command { argv, root, env } => {
                vars.insert("file", file.display().to_string());
                let argv: Vec<String> = argv.iter().map(|a| fill(a, &vars)).collect();
                let mut env = env.clone();
                env.insert("RATCHET_ARTIFACT_FILE".into(), file.display().to_string());
                env.insert("RATCHET_ARTIFACT_DIGEST".into(), digest.clone());
                env.insert("RATCHET_ARTIFACT_NAME".into(), name.clone());
                let e = ratchet_gate::proc::run(
                    &ratchet_gate::proc::Run {
                        argv: argv.clone(),
                        cwd: root.clone(),
                        env,
                        timeout: Some(std::time::Duration::from_secs(300)),
                        output: ratchet_gate::proc::Output::Capture,
                    },
                    &mut |_| {},
                )?;
                let link = e
                    .stdout
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .unwrap_or("")
                    .to_string();
                if !e.ok() || link.is_empty() {
                    return Err(Error::new(format!(
                        "`{}` {} and printed {}",
                        argv.join(" "),
                        e.text(),
                        if link.is_empty() { "no link" } else { "a link" }
                    )));
                }
                link
            }
        };
        Ok(Artifact {
            name,
            digest,
            bytes,
            path: String::new(),
            link,
        })
    }
}

fn git(
    cache: &Path,
    env: &BTreeMap<String, String>,
    args: &[&str],
    index: Option<&Path>,
) -> Result<String> {
    let mut c = Command::new("git");
    c.arg("-C")
        .arg(cache)
        .args(args)
        .env_clear()
        .envs(env)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    let out = c
        .output()
        .map_err(|e| Error::new(format!("couldn't run git: {e}")))?;
    if !out.status.success() {
        return Err(Error::new(format!(
            "git {}: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Commits a file at a path on a branch of a repository and pushes it, through a bare cache; the commit
/// that holds it. A file already there with these bytes is not committed again.
fn git_put(
    cache: &Path,
    repo: &str,
    branch: &str,
    path: &str,
    file: &Path,
    author: &str,
    env: &BTreeMap<String, String>,
) -> Result<String> {
    if !cache.join("HEAD").is_file() {
        std::fs::create_dir_all(cache)?;
        git(cache, env, &["init", "--quiet", "--bare"], None)?;
    }
    let (name, email) = match author.split_once('<') {
        Some((n, e)) => (
            n.trim().to_string(),
            e.trim_end_matches('>').trim().to_string(),
        ),
        None => (author.trim().to_string(), "ratchet@localhost".to_string()),
    };
    let mut env = env.clone();
    for (k, v) in [
        ("GIT_AUTHOR_NAME", &name),
        ("GIT_COMMITTER_NAME", &name),
        ("GIT_AUTHOR_EMAIL", &email),
        ("GIT_COMMITTER_EMAIL", &email),
    ] {
        env.insert(k.into(), v.clone());
    }
    let local = format!("refs/heads/{branch}");
    let file_s = file.display().to_string();
    let mut last = String::new();
    for _ in 0..4 {
        let remote = git(cache, &env, &["ls-remote", repo, &local], None)?;
        let parent = if remote.trim().is_empty() {
            None
        } else {
            git(
                cache,
                &env,
                &[
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    repo,
                    &format!("+{local}:{local}"),
                ],
                None,
            )?;
            Some(git(cache, &env, &["rev-parse", &local], None)?)
        };
        let blob = git(cache, &env, &["hash-object", "-w", &file_s], None)?;
        if let Some(p) = &parent
            && git(cache, &env, &["rev-parse", &format!("{p}:{path}")], None)
                .ok()
                .as_deref()
                == Some(blob.as_str())
        {
            return git(
                cache,
                &env,
                &["log", "-1", "--format=%H", p, "--", path],
                None,
            );
        }
        let index = cache.join(format!("index-{}", std::process::id()));
        let _ = std::fs::remove_file(&index);
        match &parent {
            Some(p) => git(cache, &env, &["read-tree", p], Some(&index))?,
            None => git(cache, &env, &["read-tree", "--empty"], Some(&index))?,
        };
        git(
            cache,
            &env,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("100644,{blob},{path}"),
            ],
            Some(&index),
        )?;
        let tree = git(cache, &env, &["write-tree"], Some(&index))?;
        let _ = std::fs::remove_file(&index);
        let msg = format!("Add {path}");
        let mut args = vec!["commit-tree", tree.as_str(), "-m", msg.as_str()];
        if let Some(p) = &parent {
            args.push("-p");
            args.push(p);
        }
        let commit = git(cache, &env, &args, None)?;
        match git(
            cache,
            &env,
            &["push", "--quiet", repo, &format!("{commit}:{local}")],
            None,
        ) {
            Ok(_) => {
                let _ = git(cache, &env, &["update-ref", &local, &commit], None);
                return Ok(commit);
            }
            Err(e) => last = e.0,
        }
    }
    Err(Error::new(format!(
        "couldn't push to {repo} {branch}: {last}"
    )))
}

fn forge_req(method: &str, url: String, token: Option<&str>, body: Option<Json>) -> Request {
    let mut headers = vec![
        (
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        ),
        ("User-Agent".to_string(), "ratchet-live".to_string()),
    ];
    if let Some(t) = token {
        headers.push(("Authorization".into(), format!("Bearer {t}")));
    }
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    Request {
        method: method.into(),
        url,
        headers,
        body: body.map(|b| b.to_string()),
    }
}

/// Commits a file through a forge's contents API, making the branch first if it isn't there; the commit
/// that holds it.
#[allow(clippy::too_many_arguments, reason = "one request, every part of it")]
fn forge_put(
    http: &dyn Http,
    api: &str,
    repo: &str,
    branch: &str,
    from: &str,
    path: &str,
    data: &[u8],
    token: Option<&str>,
) -> Result<String> {
    let api = api.trim_end_matches('/');
    let put = || {
        forge_req(
            "PUT",
            format!("{api}/repos/{repo}/contents/{path}"),
            token,
            Some(
                json!({ "message": format!("Add {path}"), "content": base64(data), "branch": branch }),
            ),
        )
    };
    let commit_of = |r: &ratchet_http::Response| -> Option<String> {
        serde_json::from_str::<Json>(&r.body)
            .ok()?
            .pointer("/commit/sha")?
            .as_str()
            .map(str::to_string)
    };
    let r = http.send(&put()).map_err(Error::new)?;
    if (200..300).contains(&r.status) {
        return commit_of(&r).ok_or_else(|| Error::new("the forge's answer names no commit"));
    }
    let lower = r.body.to_ascii_lowercase();
    if r.status == 422 && lower.contains("sha") && !lower.contains("branch") {
        // Already there: the path is the content's, so the bytes are these. The commit that added it.
        let got = ratchet_http::json(
            http,
            &forge_req(
                "GET",
                format!("{api}/repos/{repo}/commits?sha={branch}&path={path}&per_page=1"),
                token,
                None,
            ),
        )
        .map_err(Error::new)?;
        return got
            .pointer("/0/sha")
            .and_then(Json::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                Error::new(format!(
                    "{path} is in {repo} {branch}, and no commit names it"
                ))
            });
    }
    if r.status == 404 || r.status == 422 {
        let base = ratchet_http::json(
            http,
            &forge_req(
                "GET",
                format!("{api}/repos/{repo}/git/ref/heads/{from}"),
                token,
                None,
            ),
        )
        .map_err(Error::new)?;
        let sha = base
            .pointer("/object/sha")
            .and_then(Json::as_str)
            .ok_or_else(|| {
                Error::new(format!(
                    "{repo} has no branch {from} to start {branch} from"
                ))
            })?;
        ratchet_http::json(
            http,
            &forge_req(
                "POST",
                format!("{api}/repos/{repo}/git/refs"),
                token,
                Some(json!({ "ref": format!("refs/heads/{branch}"), "sha": sha })),
            ),
        )
        .map_err(Error::new)?;
        let r = http.send(&put()).map_err(Error::new)?;
        if (200..300).contains(&r.status) {
            return commit_of(&r).ok_or_else(|| Error::new("the forge's answer names no commit"));
        }
        return Err(Error::new(format!(
            "PUT {path} answered {}: {}",
            r.status,
            r.body.chars().take(300).collect::<String>()
        )));
    }
    Err(Error::new(format!(
        "PUT {path} answered {}: {}",
        r.status,
        r.body.chars().take(300).collect::<String>()
    )))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
    use super::*;

    #[test]
    fn dates_names_and_base64() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_788), (2026, 12, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(safe_name(Path::new("/x/a shot (1).png")), "a_shot__1_.png");
        assert_eq!(safe_name(Path::new(".hidden")), "file.hidden");
        let mut v = BTreeMap::new();
        v.insert("yyyy", "2026".to_string());
        v.insert("mm", "12".to_string());
        assert_eq!(fill("evidence/{yyyy}-{mm}", &v), "evidence/2026-12");
    }
}
