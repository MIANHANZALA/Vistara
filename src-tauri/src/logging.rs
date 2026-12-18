use std::fs::{self, OpenOptions};
use std::path::Path;
use std::sync::Mutex;
use tracing_subscriber::{fmt, EnvFilter};

pub fn init_logging(log_dir: &Path) {
    let _ = fs::create_dir_all(log_dir);
    let log_path = log_dir.join("vistara.log");

    let file = OpenOptions::new().create(true).append(true).open(&log_path);

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    match file {
        Ok(f) => {
            let _ = fmt()
                .with_env_filter(filter)
                .with_ansi(false)
                .with_writer(Mutex::new(f))
                .try_init();
        }
        Err(_) => {
            let _ = fmt().with_env_filter(filter).with_ansi(false).try_init();
        }
    }
}
