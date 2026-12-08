use laravel::prelude::*;

use crate::actions::plugins::requests;
use crate::support::plugins::Area;

/// Everything no other route claims ends here. When the first part of the path is a plugin's
/// mount, like `/shop/cart`, the plugin answers; anything else is a 404.
pub async fn show(request: Request) -> laravel::Result<Response> {
    let path = request.path().trim_matches('/').to_owned();
    let (mount, rest) = path.split_once('/').unwrap_or((&path, ""));

    let Some(plugin) = requests::mounted_at(mount).await? else {
        return Err(laravel::abort(404));
    };

    requests::dispatch(&request, &plugin, Area::Site, rest).await
}
