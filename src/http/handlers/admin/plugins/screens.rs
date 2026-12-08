use laravel::prelude::*;
use serde::Deserialize;

use crate::actions::plugins::requests;
use crate::support::plugins::Area;

#[derive(Deserialize)]
pub struct Screen {
    plugin: String,
    path: Option<String>,
}

/// A plugin's own admin screens, at `/admin/x/<plugin>/...`. Each route names the capability it
/// needs, and FreyaCMS checks it before the plugin hears about the request.
pub async fn show(Params(screen): Params<Screen>, request: Request) -> laravel::Result<Response> {
    let Some(plugin) = requests::named(&screen.plugin).await? else {
        return Err(laravel::abort(404));
    };

    requests::dispatch(
        &request,
        &plugin,
        Area::Admin,
        screen.path.as_deref().unwrap_or_default(),
    )
    .await
}
