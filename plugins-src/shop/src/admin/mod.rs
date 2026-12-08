//! The shop's screens in the FreyaCMS admin. FreyaCMS has already checked that the signed-in
//! user holds the capability each route names before any of this runs.

pub mod carts;
pub mod dashboard;
pub mod import;
pub mod inventory;
pub mod orders;
pub mod products;
pub mod resources;
pub mod ui;

use serde_json::Value;

use crate::host::Res;
use crate::util::{Req, status};

pub fn handle(req: &Req) -> Res<Value> {
    let route = req.route();
    let (group, action) = route.split_once('.').unwrap_or((route, "index"));

    match group {
        "dashboard" => dashboard::show(req),
        "products" if action.starts_with("import") => import::handle(req, action),
        "products" => products::handle(req, action),
        "orders" => orders::handle(req, action),
        "inventory" => inventory::handle(req, action),
        "carts" => carts::handle(req, action),
        "appearance" => crate::appearance::handle(req, action),
        other => match resources::find(other) {
            Some(resource) => resources::handle(req, resource, action),
            None => Ok(status(404)),
        },
    }
}
