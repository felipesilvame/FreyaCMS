use laravel::prelude::*;

use crate::actions::plugins::requests;
use crate::support::plugins::Area;

/// A plugin's own API, at `/api/x/<plugin>/...`. No session and no signed-in user: the plugin
/// decides who may call it, from the bearer token or a signature it checks itself.
pub async fn show(Params((slug, path)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    let Some(plugin) = requests::named(&slug).await? else {
        return Err(laravel::abort(404));
    };

    requests::dispatch(&request, &plugin, Area::Api, &path).await
}
