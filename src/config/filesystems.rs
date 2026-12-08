use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

/// Installed plugins live on the private `plugins` disk, a `plugins/` folder unless `PLUGINS_ROOT` moves it.
/// The media library lives on the `public` disk; `MEDIA_ROOT` moves it off the app's own
/// storage, e.g. onto a mounted device in production.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    let root = env
        .get::<String>("MEDIA_ROOT")
        .filter(|root| !root.is_empty())
        .unwrap_or_else(|| "storage/app/public".into());

    filesystems.add_disk("public", LocalDisk::new(root).mount("/storage").public());

    let plugins = env
        .get::<String>("PLUGINS_ROOT")
        .filter(|root| !root.is_empty())
        .unwrap_or_else(|| "plugins".into());

    filesystems.add_disk("plugins", LocalDisk::new(plugins));

    filesystems
}
