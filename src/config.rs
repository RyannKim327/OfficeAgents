use std::{env, path::PathBuf, time::Duration};

#[derive(Clone, Debug)]
pub struct Config {
    pub opencode_bin: String,
    pub model: Option<String>,
    pub agent: Option<String>,
    pub workdir: PathBuf,
    pub auto_interval: Duration,
    pub tick: Duration,
    pub no_auto: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            opencode_bin: env::var("OFFICE_OPENCODE_BIN")
                .unwrap_or_else(|_| "opencode".to_string()),
            model: env::var("OPENCODE_MODEL").ok(),
            agent: env::var("OPENCODE_AGENT").ok(),
            workdir: env::var("OFFICE_WORKDIR")
                .ok()
                .map(|raw| resolve_path(&raw))
                .unwrap_or_else(|| env::current_dir().unwrap_or_default()),
            auto_interval: Duration::from_secs(env_u64("OFFICE_AUTO_INTERVAL", 45)),
            tick: Duration::from_millis(env_u64("OFFICE_TICK_MS", 120)),
            no_auto: env_bool("OFFICE_NO_AUTO"),
        }
    }
}

impl Config {
    pub fn parse() -> Result<Option<Self>, String> {
        let mut cfg = Self::default();
        let mut args = env::args().skip(1);

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--help" | "-h" => return Ok(None),
                "--no-auto" => cfg.no_auto = true,
                "--model" => cfg.model = Some(value(&mut args, "--model")?),
                "--agent" => cfg.agent = Some(value(&mut args, "--agent")?),
                "--opencode-bin" => {
                    cfg.opencode_bin = value(&mut args, "--opencode-bin")?;
                }
                "--workdir" => {
                    cfg.workdir = resolve_path(&value(&mut args, "--workdir")?);
                }
                "--auto-interval" => {
                    let raw = value(&mut args, "--auto-interval")?;
                    let secs = raw
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --auto-interval: {raw}"))?;
                    cfg.auto_interval = Duration::from_secs(secs.max(3));
                }
                "--tick-ms" => {
                    let raw = value(&mut args, "--tick-ms")?;
                    let ms = raw
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --tick-ms: {raw}"))?;
                    cfg.tick = Duration::from_millis(ms.clamp(30, 2_000));
                }
                other => return Err(format!("unknown argument: {other}\n\n{}", Self::usage())),
            }
        }

        Ok(Some(cfg))
    }

    pub fn usage() -> &'static str {
        "Agent Office (TUI)\n\n\
         Usage: office-agents [options]\n\n\
         Options:\n\
           --model <provider/model>   Model passed to opencode (or OPENCODE_MODEL)\n\
           --agent <name>             Override the role agent for every actor\n\
            --workdir <path>           Project folder for tasks (default: current folder)\n\
           --opencode-bin <path>      opencode executable (or OFFICE_OPENCODE_BIN)\n\
           --auto-interval <secs>     Seconds between agent-to-agent chats (default 45)\n\
           --tick-ms <ms>             Simulation tick (default 120)\n\
           --no-auto                  Disable autonomous conversations\n\
           -h, --help                 Show this help\n\n\
         Authentication comes from your existing opencode credentials in this terminal.\n\
         No API key is read, stored, or printed by this app."
    }
}

fn value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next().ok_or_else(|| format!("{flag} needs a value"))
}

fn resolve_path(raw: &str) -> PathBuf {
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        path
    } else {
        env::current_dir().unwrap_or_default().join(path)
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_bool(name: &str) -> bool {
    matches!(
        env::var(name).ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes" | "YES" | "on" | "ON")
    )
}
